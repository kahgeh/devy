use anyhow::Result;
use std::net::TcpListener;
use std::path::Path;

use crate::database::Database;
use crate::git::GitInfo;
use crate::models::{PortConfig, PortEntry};

pub struct PortManager {
    db: Database,
}

impl PortManager {
    pub fn new() -> Result<Self> {
        Ok(Self {
            db: Database::open()?,
        })
    }

    pub fn register(&self, app: &str, config: &PortConfig, path: &Path) -> Result<()> {
        let canonical_path = path.canonicalize()?;
        let git_info = GitInfo::from_path(&canonical_path)?;
        
        let app_name = self.build_app_name(app, &git_info);
        
        let mut entry = PortEntry::new(app_name, canonical_path)
            .with_ports(config.http_port, config.https_port);
        
        if let Some(info) = git_info {
            entry = entry.with_git_info(
                Some(info.root),
                info.worktree_branch,
                info.is_worktree,
            );
        }
        
        self.db.insert_or_update(&entry)?;
        Ok(())
    }

    pub fn register_aligned(&self, app: &str, path: &Path) -> Result<(u16, u16)> {
        let (http, https) = self.find_aligned_ports()?;
        let config = PortConfig::new().with_http(http).with_https(https);
        self.register(app, &config, path)?;
        Ok((http, https))
    }

    pub fn remove(&self, app: &str) -> Result<bool> {
        self.db.remove(app)
    }

    pub fn query_by_path(&self, path: &Path) -> Result<Option<PortEntry>> {
        if let Some(entry) = self.db.get_by_path(path)? {
            return Ok(Some(entry));
        }
        
        let git_info = GitInfo::from_path(path)?;
        let Some(info) = git_info else {
            return Ok(None);
        };
        
        self.db.get_by_git_root(&info.root)
    }

    pub fn list_all(&self) -> Result<Vec<PortEntry>> {
        self.db.list_all()
    }

    pub fn find_next_port(&self, start: u16, port_type: &str) -> Result<u16> {
        let default_start = match port_type {
            "https" => 8000,
            _ => 7000,
        };
        
        let mut port = if start > 0 { start } else { default_start };
        let max_port = 65535;
        
        while port <= max_port {
            if !self.db.is_port_registered(port, None)? && Self::is_port_available(port) {
                return Ok(port);
            }
            port += 1;
        }
        
        Err(anyhow::anyhow!("No available ports found starting from {}", start))
    }

    pub fn find_aligned_ports(&self) -> Result<(u16, u16)> {
        let mut offset = 0u16;
        let max_offset = 999u16;
        
        while offset <= max_offset {
            let http_port = 7000 + offset;
            let https_port = 8000 + offset;
            
            if !self.db.is_port_registered(http_port, None)? 
                && !self.db.is_port_registered(https_port, None)?
                && Self::is_port_available(http_port) 
                && Self::is_port_available(https_port) {
                return Ok((http_port, https_port));
            }
            
            offset += 1;
        }
        
        Err(anyhow::anyhow!("No aligned port pair available in ranges 7000-7999 and 8000-8999"))
    }

    pub fn check_conflict(&self, app: &str, port: u16) -> Result<Option<String>> {
        self.db.get_conflicting_app(port, app)
    }

    pub fn resolve_conflict(&self, start_port: u16) -> Result<u16> {
        self.find_next_port(start_port, if start_port >= 8000 { "https" } else { "http" })
    }

    pub fn compact(&self, maintain_alignment: bool, dry_run: bool) -> Result<Vec<CompactChange>> {
        let entries = self.list_all()?;
        
        let changes = if maintain_alignment {
            self.compact_aligned(&entries)?
        } else {
            self.compact_tight(&entries)?
        };
        
        if !dry_run && !changes.is_empty() {
            for change in &changes {
                let entry = entries.iter()
                    .find(|e| e.app == change.app)
                    .ok_or_else(|| anyhow::anyhow!("Entry not found"))?;
                
                let mut updated = entry.clone();
                updated.http_port = change.new_http;
                updated.https_port = change.new_https;
                
                self.db.insert_or_update(&updated)?;
            }
        }
        
        Ok(changes)
    }

    fn compact_aligned(&self, entries: &[PortEntry]) -> Result<Vec<CompactChange>> {
        let mut changes = Vec::new();
        let mut next_offset = 0u16;
        
        let mut sorted = entries.to_vec();
        sorted.sort_by_key(|e| {
            std::cmp::min(
                e.http_port.unwrap_or(9999),
                e.https_port.unwrap_or(9999)
            )
        });
        
        for entry in sorted {
            let needs_both = entry.http_port.is_some() && entry.https_port.is_some();
            let needs_http = entry.http_port.is_some() && entry.https_port.is_none();
            let needs_https = entry.http_port.is_none() && entry.https_port.is_some();
            
            let (new_http, new_https) = if needs_both {
                let (h, s) = self.find_next_aligned_offset(&mut next_offset, entries, &entry.app)?;
                (Some(h), Some(s))
            } else if needs_http {
                let h = self.find_next_http(&mut next_offset, entries, &entry.app)?;
                (Some(h), None)
            } else if needs_https {
                let s = self.find_next_https(&mut next_offset, entries, &entry.app)?;
                (None, Some(s))
            } else {
                (None, None)
            };
            
            if new_http != entry.http_port || new_https != entry.https_port {
                changes.push(CompactChange {
                    app: entry.app.clone(),
                    old_http: entry.http_port,
                    old_https: entry.https_port,
                    new_http,
                    new_https,
                });
            }
        }
        
        Ok(changes)
    }

    fn compact_tight(&self, entries: &[PortEntry]) -> Result<Vec<CompactChange>> {
        let mut changes = Vec::new();
        let mut next_http = 7000u16;
        let mut next_https = 8000u16;
        
        let mut sorted = entries.to_vec();
        sorted.sort_by_key(|e| e.app.clone());
        
        for entry in sorted {
            let new_http = if entry.http_port.is_some() {
                let port = self.find_next_available(&mut next_http, 7999, entries, &entry.app)?;
                Some(port)
            } else {
                None
            };
            
            let new_https = if entry.https_port.is_some() {
                let port = self.find_next_available(&mut next_https, 8999, entries, &entry.app)?;
                Some(port)
            } else {
                None
            };
            
            if new_http != entry.http_port || new_https != entry.https_port {
                changes.push(CompactChange {
                    app: entry.app.clone(),
                    old_http: entry.http_port,
                    old_https: entry.https_port,
                    new_http,
                    new_https,
                });
            }
        }
        
        Ok(changes)
    }

    fn find_next_aligned_offset(&self, offset: &mut u16, entries: &[PortEntry], exclude_app: &str) -> Result<(u16, u16)> {
        while *offset <= 999 {
            let http = 7000 + *offset;
            let https = 8000 + *offset;
            
            let available = !entries.iter().any(|e| {
                e.app != exclude_app && (
                    e.http_port == Some(http) || 
                    e.https_port == Some(https) ||
                    e.http_port == Some(https) ||
                    e.https_port == Some(http)
                )
            });
            
            if available && Self::is_port_available(http) && Self::is_port_available(https) {
                *offset += 1;
                return Ok((http, https));
            }
            *offset += 1;
        }
        
        Err(anyhow::anyhow!("No aligned ports available"))
    }

    fn find_next_http(&self, offset: &mut u16, entries: &[PortEntry], exclude_app: &str) -> Result<u16> {
        while *offset <= 999 {
            let port = 7000 + *offset;
            
            let available = !entries.iter().any(|e| {
                e.app != exclude_app && (e.http_port == Some(port) || e.https_port == Some(port))
            });
            
            if available && Self::is_port_available(port) {
                *offset += 1;
                return Ok(port);
            }
            *offset += 1;
        }
        
        Err(anyhow::anyhow!("No HTTP port available"))
    }

    fn find_next_https(&self, offset: &mut u16, entries: &[PortEntry], exclude_app: &str) -> Result<u16> {
        while *offset <= 999 {
            let port = 8000 + *offset;
            
            let available = !entries.iter().any(|e| {
                e.app != exclude_app && (e.https_port == Some(port) || e.http_port == Some(port))
            });
            
            if available && Self::is_port_available(port) {
                *offset += 1;
                return Ok(port);
            }
            *offset += 1;
        }
        
        Err(anyhow::anyhow!("No HTTPS port available"))
    }

    fn find_next_available(&self, start: &mut u16, max: u16, entries: &[PortEntry], exclude_app: &str) -> Result<u16> {
        while *start <= max {
            let available = !entries.iter().any(|e| {
                e.app != exclude_app && (
                    e.http_port == Some(*start) || e.https_port == Some(*start)
                )
            });
            
            if available && Self::is_port_available(*start) {
                let port = *start;
                *start += 1;
                return Ok(port);
            }
            *start += 1;
        }
        
        Err(anyhow::anyhow!("No port available in range"))
    }

    fn is_port_available(port: u16) -> bool {
        TcpListener::bind(("127.0.0.1", port)).is_ok()
    }

    fn build_app_name(&self, base_name: &str, git_info: &Option<GitInfo>) -> String {
        let Some(info) = git_info else {
            return base_name.to_string();
        };
        
        if !info.is_worktree {
            return base_name.to_string();
        }
        
        let Some(ref branch) = info.worktree_branch else {
            return base_name.to_string();
        };
        
        if base_name.contains(':') {
            return base_name.to_string();
        }
        
        format!("{}:{}", base_name, branch)
    }
}

#[derive(Debug)]
pub struct CompactChange {
    pub app: String,
    pub old_http: Option<u16>,
    pub old_https: Option<u16>,
    pub new_http: Option<u16>,
    pub new_https: Option<u16>,
}

impl CompactChange {
    pub fn format_old_ports(&self) -> String {
        format_ports(&self.old_http, &self.old_https)
    }

    pub fn format_new_ports(&self) -> String {
        format_ports(&self.new_http, &self.new_https)
    }
}

fn format_ports(http: &Option<u16>, https: &Option<u16>) -> String {
    let mut result = String::new();
    if let Some(h) = http {
        result.push_str(&format!("{}", h));
    }
    if let Some(s) = https {
        if !result.is_empty() {
            result.push_str(", ");
        }
        result.push_str(&format!("{} (HTTPS)", s));
    }
    if result.is_empty() {
        result = "None".to_string();
    }
    result
}