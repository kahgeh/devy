use anyhow::Result;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};

use crate::models::PortConfig;

#[derive(Debug, Serialize, Deserialize)]
struct ServerConfig {
    #[serde(skip_serializing_if = "Option::is_none")]
    port: Option<u16>,
    #[serde(skip_serializing_if = "Option::is_none")]
    https_port: Option<u16>,
}

#[derive(Debug, Serialize, Deserialize)]
struct TomlConfig {
    server: ServerConfig,
}

pub struct ConfigManager;

impl ConfigManager {
    pub fn read_from_path(path: &Path) -> Result<PortConfig> {
        let config_path = Self::find_config_file(path)?;
        let Some(config_path) = config_path else {
            return Err(anyhow::anyhow!("No config file found"));
        };
        
        Self::read_from_file(&config_path)
    }
    
    pub fn read_from_file(file: &Path) -> Result<PortConfig> {
        if !file.exists() {
            return Err(anyhow::anyhow!("Config file does not exist"));
        }
        
        let content = fs::read_to_string(file)?;
        let config: TomlConfig = toml::from_str(&content)?;
        
        Ok(PortConfig {
            http_port: config.server.port,
            https_port: config.server.https_port,
        })
    }
    
    pub fn write_to_path(path: &Path, ports: &PortConfig) -> Result<()> {
        let config_path = path.join("config").join("local.toml");
        let config_dir = config_path.parent().unwrap();
        
        fs::create_dir_all(config_dir)?;
        
        let config = if config_path.exists() {
            Self::update_existing(&config_path, ports)?
        } else {
            Self::create_new(ports)
        };
        
        let content = toml::to_string_pretty(&config)?;
        fs::write(&config_path, content)?;
        
        Ok(())
    }
    
    fn find_config_file(path: &Path) -> Result<Option<PathBuf>> {
        let config_dir = path.join("config");
        if !config_dir.exists() {
            return Ok(None);
        }
        
        let local_config = config_dir.join("local.toml");
        if local_config.exists() {
            return Ok(Some(local_config));
        }
        
        let branch = crate::git::GitInfo::get_current_branch(path);
        if let Some(branch) = branch {
            let branch_config = config_dir.join(format!("local_{}.toml", branch));
            if branch_config.exists() {
                return Ok(Some(branch_config));
            }
            
            let normalized_branch = branch.replace('-', "_");
            let normalized_config = config_dir.join(format!("local_{}.toml", normalized_branch));
            if normalized_config.exists() {
                return Ok(Some(normalized_config));
            }
        }
        
        for entry in fs::read_dir(&config_dir)? {
            let entry = entry?;
            let path = entry.path();
            if let Some(name) = path.file_name().and_then(|n| n.to_str()) {
                if name.starts_with("local_") && name.ends_with(".toml") {
                    return Ok(Some(path));
                }
            }
        }
        
        Ok(None)
    }
    
    fn update_existing(path: &Path, ports: &PortConfig) -> Result<toml::Value> {
        let content = fs::read_to_string(path)?;
        let mut existing: toml::Value = toml::from_str(&content)?;
        
        let Some(table) = existing.as_table_mut() else {
            return Ok(Self::create_new(ports));
        };
        
        let server_table = table
            .entry("server")
            .or_insert_with(|| toml::Value::Table(toml::Table::new()))
            .as_table_mut()
            .ok_or_else(|| anyhow::anyhow!("Invalid server config"))?;
        
        if let Some(port) = ports.http_port {
            server_table.insert("port".to_string(), toml::Value::Integer(port as i64));
        }
        if let Some(https_port) = ports.https_port {
            server_table.insert("https_port".to_string(), toml::Value::Integer(https_port as i64));
        }
        
        Ok(existing)
    }
    
    fn create_new(ports: &PortConfig) -> toml::Value {
        let config = TomlConfig {
            server: ServerConfig {
                port: ports.http_port,
                https_port: ports.https_port,
            },
        };
        
        toml::Value::try_from(config).unwrap()
    }
}