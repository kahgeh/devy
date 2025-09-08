use anyhow::Result;
use rusqlite::{params, Connection};
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::PortEntry;

pub struct Database {
    conn: Connection,
}

impl Database {
    pub fn open() -> Result<Self> {
        let path = Self::get_current_path()?;
        Self::open_at(&path)
    }

    pub fn open_at(path: &Path) -> Result<Self> {
        let conn = Connection::open(path)?;
        let db = Self { conn };
        db.initialize()?;
        Ok(db)
    }

    pub fn init_local(force: bool) -> Result<PathBuf> {
        let db_path = PathBuf::from("registry.db");
        
        if db_path.exists() {
            if force {
                fs::remove_file(&db_path)?;
                println!("Removed existing database");
            } else {
                return Err(anyhow::anyhow!("Database already exists. Use --force to recreate"));
            }
        }
        
        let _ = Self::open_at(&db_path)?;
        println!("Initialized database at {}", db_path.display());
        
        Ok(db_path)
    }
    
    pub fn get_current_path() -> Result<PathBuf> {
        if let Ok(custom_path) = std::env::var("DEVY_DB") {
            Ok(PathBuf::from(custom_path))
        } else {
            Self::default_path()
        }
    }

    fn default_path() -> Result<PathBuf> {
        let config_dir = dirs::config_dir()
            .ok_or_else(|| anyhow::anyhow!("Could not determine config directory"))?;
        let devy_dir = config_dir.join("devy");
        fs::create_dir_all(&devy_dir)?;
        Ok(devy_dir.join("registry.db"))
    }

    fn initialize(&self) -> Result<()> {
        self.conn.execute(
            "CREATE TABLE IF NOT EXISTS ports (
                app TEXT PRIMARY KEY,
                port INTEGER,
                https_port INTEGER,
                path TEXT NOT NULL,
                git_root TEXT,
                worktree_name TEXT,
                is_worktree BOOLEAN DEFAULT 0
            )",
            [],
        )?;

        let _ = self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_port_unique 
             ON ports(port) WHERE port IS NOT NULL",
            [],
        );
        let _ = self.conn.execute(
            "CREATE UNIQUE INDEX IF NOT EXISTS idx_https_port_unique 
             ON ports(https_port) WHERE https_port IS NOT NULL",
            [],
        );

        Ok(())
    }

    pub fn insert_or_update(&self, entry: &PortEntry) -> Result<()> {
        let path_str = entry.path.to_string_lossy();
        
        self.conn.execute(
            "INSERT OR REPLACE INTO ports 
             (app, port, https_port, path, git_root, worktree_name, is_worktree) 
             VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![
                entry.app,
                entry.http_port,
                entry.https_port,
                path_str.as_ref(),
                entry.git_root,
                entry.worktree_name,
                entry.is_worktree,
            ],
        )?;
        
        Ok(())
    }

    pub fn remove(&self, app: &str) -> Result<bool> {
        let rows_affected = self.conn.execute(
            "DELETE FROM ports WHERE app = ?1",
            params![app],
        )?;
        
        Ok(rows_affected > 0)
    }

    pub fn get_by_path(&self, path: &Path) -> Result<Option<PortEntry>> {
        let canonical_path = path.canonicalize()?;
        let path_str = canonical_path.to_string_lossy();
        
        let mut stmt = self.conn.prepare(
            "SELECT app, port, https_port, path, git_root, worktree_name, is_worktree 
             FROM ports WHERE path = ?1"
        )?;
        
        let entry = stmt.query_row(params![path_str.as_ref()], |row| {
            Ok(PortEntry {
                app: row.get(0)?,
                http_port: row.get(1)?,
                https_port: row.get(2)?,
                path: PathBuf::from(row.get::<_, String>(3)?),
                git_root: row.get(4)?,
                worktree_name: row.get(5)?,
                is_worktree: row.get(6)?,
            })
        }).ok();
        
        Ok(entry)
    }

    pub fn get_by_git_root(&self, git_root: &str) -> Result<Option<PortEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT app, port, https_port, path, git_root, worktree_name, is_worktree 
             FROM ports WHERE git_root = ?1 LIMIT 1"
        )?;
        
        let entry = stmt.query_row(params![git_root], |row| {
            Ok(PortEntry {
                app: row.get(0)?,
                http_port: row.get(1)?,
                https_port: row.get(2)?,
                path: PathBuf::from(row.get::<_, String>(3)?),
                git_root: row.get(4)?,
                worktree_name: row.get(5)?,
                is_worktree: row.get(6)?,
            })
        }).ok();
        
        Ok(entry)
    }

    pub fn list_all(&self) -> Result<Vec<PortEntry>> {
        let mut stmt = self.conn.prepare(
            "SELECT app, port, https_port, path, git_root, worktree_name, is_worktree 
             FROM ports ORDER BY app"
        )?;
        
        let entries = stmt.query_map([], |row| {
            Ok(PortEntry {
                app: row.get(0)?,
                http_port: row.get(1)?,
                https_port: row.get(2)?,
                path: PathBuf::from(row.get::<_, String>(3)?),
                git_root: row.get(4)?,
                worktree_name: row.get(5)?,
                is_worktree: row.get(6)?,
            })
        })?;
        
        Ok(entries.filter_map(Result::ok).collect())
    }

    pub fn is_port_registered(&self, port: u16, exclude_app: Option<&str>) -> Result<bool> {
        let query = match exclude_app {
            Some(app) => {
                let mut stmt = self.conn.prepare(
                    "SELECT COUNT(*) FROM ports 
                     WHERE (port = ?1 OR https_port = ?1) AND app != ?2"
                )?;
                stmt.query_row(params![port, app], |row| row.get::<_, i64>(0))?
            }
            None => {
                let mut stmt = self.conn.prepare(
                    "SELECT COUNT(*) FROM ports 
                     WHERE port = ?1 OR https_port = ?1"
                )?;
                stmt.query_row(params![port], |row| row.get::<_, i64>(0))?
            }
        };
        
        Ok(query > 0)
    }

    pub fn get_conflicting_app(&self, port: u16, exclude_app: &str) -> Result<Option<String>> {
        let mut stmt = self.conn.prepare(
            "SELECT app FROM ports 
             WHERE (port = ?1 OR https_port = ?1) AND app != ?2 
             LIMIT 1"
        )?;
        
        let app = stmt.query_row(params![port, exclude_app], |row| {
            row.get::<_, String>(0)
        }).ok();
        
        Ok(app)
    }
}