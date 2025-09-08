use anyhow::Result;
use std::collections::HashSet;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::config::ConfigManager;
use crate::git::GitInfo;
use crate::models::PortConfig;

pub struct Scanner {
    ignored_dirs: Arc<HashSet<&'static str>>,
}

impl Scanner {
    pub fn new() -> Self {
        let mut ignored = HashSet::new();
        ignored.insert("node_modules");
        ignored.insert("target");
        ignored.insert(".git");
        ignored.insert("dist");
        ignored.insert("build");
        ignored.insert(".next");
        ignored.insert("coverage");
        ignored.insert("vendor");
        
        Self {
            ignored_dirs: Arc::new(ignored),
        }
    }
    
    pub fn discover_configs(&self, root: &Path) -> Result<Vec<ConfigFile>> {
        let mut configs = Vec::new();
        let mut dirs_to_visit = vec![root.to_path_buf()];
        let mut visited = HashSet::new();
        
        while let Some(dir) = dirs_to_visit.pop() {
            if !visited.insert(dir.clone()) {
                continue;
            }
            
            if let Some(config) = self.check_for_config(&dir)? {
                configs.push(config);
            }
            
            self.add_subdirs(&dir, &mut dirs_to_visit)?;
        }
        
        Ok(configs)
    }
    
    fn check_for_config(&self, dir: &Path) -> Result<Option<ConfigFile>> {
        let config_dir = dir.join("config");
        if !config_dir.exists() || !config_dir.is_dir() {
            return Ok(None);
        }
        
        let local_config = config_dir.join("local.toml");
        if local_config.exists() {
            return Ok(Some(ConfigFile {
                path: local_config,
                project_path: dir.to_path_buf(),
            }));
        }
        
        let branch = GitInfo::get_current_branch(dir);
        if let Some(branch) = branch {
            let branch_config = config_dir.join(format!("local_{}.toml", branch));
            if branch_config.exists() {
                return Ok(Some(ConfigFile {
                    path: branch_config,
                    project_path: dir.to_path_buf(),
                }));
            }
            
            let normalized = branch.replace('-', "_");
            let normalized_config = config_dir.join(format!("local_{}.toml", normalized));
            if normalized_config.exists() {
                return Ok(Some(ConfigFile {
                    path: normalized_config,
                    project_path: dir.to_path_buf(),
                }));
            }
        }
        
        for entry in fs::read_dir(&config_dir)? {
            let entry = entry?;
            let path = entry.path();
            let Some(name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            
            if !name.starts_with("local_") || !name.ends_with(".toml") {
                continue;
            }
            
            return Ok(Some(ConfigFile {
                path,
                project_path: dir.to_path_buf(),
            }));
        }
        
        Ok(None)
    }
    
    fn add_subdirs(&self, dir: &Path, dirs_to_visit: &mut Vec<PathBuf>) -> Result<()> {
        let entries = fs::read_dir(dir)?;
        
        for entry in entries {
            let entry = entry?;
            let path = entry.path();
            
            if !path.is_dir() {
                continue;
            }
            
            let Some(dir_name) = path.file_name().and_then(|n| n.to_str()) else {
                continue;
            };
            
            if dir_name.starts_with('.') || self.ignored_dirs.contains(dir_name) {
                continue;
            }
            
            if self.should_skip_via_gitignore(dir, dir_name)? {
                continue;
            }
            
            dirs_to_visit.push(path);
        }
        
        Ok(())
    }
    
    fn should_skip_via_gitignore(&self, parent: &Path, dir_name: &str) -> Result<bool> {
        let gitignore = parent.join(".gitignore");
        if !gitignore.exists() {
            return Ok(false);
        }
        
        let content = fs::read_to_string(&gitignore)?;
        for line in content.lines() {
            let line = line.trim();
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            
            if line == dir_name || line == &format!("{}/", dir_name) {
                return Ok(true);
            }
        }
        
        Ok(false)
    }
}

#[derive(Debug)]
pub struct ConfigFile {
    pub path: PathBuf,
    pub project_path: PathBuf,
}

impl ConfigFile {
    pub fn read_ports(&self) -> Result<PortConfig> {
        ConfigManager::read_from_file(&self.path)
    }
    
    pub fn get_app_name(&self) -> Result<String> {
        let git_info = GitInfo::from_path(&self.project_path)?;
        
        let base_name = if let Some(ref info) = git_info {
            if info.is_worktree {
                let root_path = Path::new(&info.root);
                GitInfo::get_base_name(root_path)
            } else {
                GitInfo::get_base_name(&self.project_path)
            }
        } else {
            GitInfo::get_base_name(&self.project_path)
        };
        
        let Some(info) = git_info else {
            return Ok(base_name);
        };
        
        if !info.is_worktree {
            return Ok(base_name);
        }
        
        let Some(branch) = info.worktree_branch else {
            return Ok(base_name);
        };
        
        Ok(format!("{}:{}", base_name, branch))
    }
}