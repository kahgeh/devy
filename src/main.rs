use anyhow::Result;
use clap::{Parser, Subcommand};
use std::path::PathBuf;

mod config;
mod database;
mod git;
mod models;
mod port_manager;
mod scanner;

use config::ConfigManager;
use database::Database;
use models::PortConfig;
use port_manager::PortManager;
use scanner::Scanner;

#[derive(Parser)]
#[command(name = "devy")]
#[command(about = "Manage local development port numbers across projects")]
#[command(version)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    #[command(about = "Register a port for an application")]
    Register {
        #[arg(help = "Application name")]
        app: String,
        #[arg(help = "Port number (optional, auto-assigns aligned ports if not provided)")]
        port: Option<u16>,
        #[arg(short, long, help = "Project path (defaults to current directory)")]
        path: Option<PathBuf>,
        #[arg(short = 'a', long, help = "Auto-assign aligned HTTP/HTTPS ports")]
        aligned: bool,
    },
    
    #[command(about = "Query the port for a given project")]
    Query {
        #[arg(short, long, help = "Project path (defaults to current directory)")]
        path: Option<PathBuf>,
    },
    
    #[command(about = "Initialize a new database in the current directory")]
    Init {
        #[arg(short, long, help = "Force recreate the database if it exists")]
        force: bool,
    },
    
    #[command(about = "Show the current database location")]
    DbPath,
    
    #[command(about = "List all registered ports")]
    List,
    
    #[command(about = "Sync ports between registry and config files")]
    Sync {
        #[arg(short = 'i', long, help = "Import mode: discover and register all config files")]
        import: bool,
        #[arg(short, long, help = "Root directory for import mode (defaults to current directory)")]
        path: Option<PathBuf>,
        #[arg(short, long, help = "Dry run - show what would be changed without making changes")]
        dry_run: bool,
        #[arg(short = 'r', long, help = "Resolve conflicts by auto-assigning new ports (import mode only)")]
        resolve_conflicts: bool,
    },
    
    #[command(about = "Remove a port registration")]
    Remove {
        #[arg(help = "Application name")]
        app: String,
    },
    
    #[command(about = "Get the next available port")]
    NextPort {
        #[arg(short, long, help = "Starting port number (defaults: HTTP=7000, HTTPS=8000)")]
        start: Option<u16>,
        #[arg(short = 't', long, help = "Port type (http, https, or aligned)", default_value = "http")]
        port_type: String,
    },
    
    #[command(about = "Scan for all projects and their ports")]
    Scan {
        #[arg(short, long, help = "Root directory to scan from (defaults to current directory)")]
        path: Option<PathBuf>,
    },
    
    #[command(about = "Compact port assignments to minimize gaps")]
    Compact {
        #[arg(short, long, help = "Preview changes without applying them")]
        dry_run: bool,
        #[arg(short = 'a', long, help = "Maintain aligned HTTP/HTTPS ports")]
        maintain_alignment: bool,
    },
}

fn main() -> Result<()> {
    let cli = Cli::parse();
    
    match cli.command {
        Commands::Register { app, port, path, aligned } => {
            cmd_register(app, port, path, aligned)
        }
        Commands::Query { path } => {
            cmd_query(path)
        }
        Commands::Init { force } => {
            cmd_init(force)
        }
        Commands::DbPath => {
            cmd_db_path()
        }
        Commands::List => {
            cmd_list()
        }
        Commands::Sync { import, path, dry_run, resolve_conflicts } => {
            cmd_sync(import, path, dry_run, resolve_conflicts)
        }
        Commands::Remove { app } => {
            cmd_remove(app)
        }
        Commands::NextPort { start, port_type } => {
            cmd_next_port(start, port_type)
        }
        Commands::Scan { path } => {
            cmd_scan(path)
        }
        Commands::Compact { dry_run, maintain_alignment } => {
            cmd_compact(dry_run, maintain_alignment)
        }
    }
}

fn cmd_register(app: String, port: Option<u16>, path: Option<PathBuf>, aligned: bool) -> Result<()> {
    let project_path = path.unwrap_or_else(|| std::env::current_dir().unwrap());
    let manager = PortManager::new()?;
    
    if aligned || port.is_none() {
        let (http, https) = manager.register_aligned(&app, &project_path)?;
        println!("Registered HTTP port {} for app '{}'", http, app);
        println!("Registered HTTPS port {} for app '{}'", https, app);
        
        let config = PortConfig::new().with_http(http).with_https(https);
        ConfigManager::write_to_path(&project_path, &config)?;
        return Ok(());
    }
    
    let Some(port) = port else {
        return Err(anyhow::anyhow!("Port number required"));
    };
    
    let config = if port >= 8000 {
        PortConfig::new().with_https(port)
    } else {
        PortConfig::new().with_http(port)
    };
    
    manager.register(&app, &config, &project_path)?;
    ConfigManager::write_to_path(&project_path, &config)?;
    
    let port_type = if port >= 8000 { "HTTPS" } else { "HTTP" };
    println!("Registered {} port {} for app '{}'", port_type, port, app);
    
    Ok(())
}

fn cmd_query(path: Option<PathBuf>) -> Result<()> {
    let project_path = path.unwrap_or_else(|| std::env::current_dir().unwrap());
    let manager = PortManager::new()?;
    
    if let Some(entry) = manager.query_by_path(&project_path)? {
        println!("App: {}", entry.app);
        if let Some(http) = entry.http_port {
            println!("HTTP Port: {}", http);
        }
        if let Some(https) = entry.https_port {
            println!("HTTPS Port: {}", https);
        }
        return Ok(());
    }
    
    match ConfigManager::read_from_path(&project_path) {
        Ok(ports) => {
            if let Some(http) = ports.http_port {
                println!("HTTP Port from config: {}", http);
            }
            if let Some(https) = ports.https_port {
                println!("HTTPS Port from config: {}", https);
            }
        }
        Err(_) => {
            println!("No port configured for this project");
        }
    }
    
    Ok(())
}

fn cmd_init(force: bool) -> Result<()> {
    match Database::init_local(force) {
        Ok(path) => {
            println!("Successfully initialized devy database at: {}", path.display());
            println!("\nYou can now use this local database by setting the DEVY_DB environment variable:");
            println!("  export DEVY_DB={}", path.canonicalize().unwrap_or(path).display());
            Ok(())
        }
        Err(e) => {
            eprintln!("Failed to initialize database: {}", e);
            std::process::exit(1);
        }
    }
}

fn cmd_db_path() -> Result<()> {
    let path = Database::get_current_path()?;
    println!("{}", path.display());
    Ok(())
}

fn cmd_list() -> Result<()> {
    let manager = PortManager::new()?;
    let entries = manager.list_all()?;
    
    if entries.is_empty() {
        println!("No ports registered");
        return Ok(());
    }
    
    println!("{:<30} {:<20} {}", "App", "Ports", "Path");
    println!("{}", "-".repeat(80));
    
    for entry in entries {
        println!("{:<30} {:<20} {}", 
            entry.app, 
            entry.format_ports(), 
            entry.path.display()
        );
    }
    
    Ok(())
}

fn cmd_sync(import: bool, path: Option<PathBuf>, dry_run: bool, resolve_conflicts: bool) -> Result<()> {
    if import {
        // Import mode: discover and register configs
        cmd_import_sync(path, dry_run, resolve_conflicts)
    } else {
        // Export mode: update config files from registry
        cmd_export_sync(dry_run)
    }
}

fn cmd_export_sync(dry_run: bool) -> Result<()> {
    let manager = PortManager::new()?;
    let entries = manager.list_all()?;
    
    if dry_run {
        println!("Dry run mode - no changes will be made:\n");
    }
    
    let mut synced = 0;
    
    for entry in entries {
        let config = PortConfig {
            http_port: entry.http_port,
            https_port: entry.https_port,
        };
        
        if dry_run {
            println!("Would sync {} ({}) to {}", 
                entry.app, entry.format_ports(), entry.path.display());
            synced += 1;
        } else if ConfigManager::write_to_path(&entry.path, &config).is_ok() {
            synced += 1;
            println!("Synced {} ({})", entry.app, entry.format_ports());
        }
    }
    
    if dry_run {
        println!("\nWould sync {} projects", synced);
    } else {
        println!("\nSynced {} projects", synced);
    }
    Ok(())
}

fn cmd_remove(app: String) -> Result<()> {
    let manager = PortManager::new()?;
    
    if manager.remove(&app)? {
        println!("Removed port registration for '{}'", app);
    } else {
        println!("No registration found for '{}'", app);
    }
    
    Ok(())
}

fn cmd_import_sync(path: Option<PathBuf>, dry_run: bool, resolve_conflicts: bool) -> Result<()> {
    let root_path = path.unwrap_or_else(|| std::env::current_dir().unwrap());
    let scanner = Scanner::new();
    let configs = scanner.discover_configs(&root_path)?;
    let manager = PortManager::new()?;
    
    println!("Found {} config files", configs.len());
    
    if dry_run {
        println!("\nDry run mode - no changes will be made:\n");
    }
    
    let mut imported = 0;
    let mut skipped = 0;
    
    for config_file in configs {
        let app_name = config_file.get_app_name()?;
        
        let ports = match config_file.read_ports() {
            Ok(p) => p,
            Err(e) => {
                if dry_run {
                    println!("Skipping {} - no port configured ({})", app_name, e);
                }
                skipped += 1;
                continue;
            }
        };
        
        let display_port = ports.http_port.or(ports.https_port).unwrap_or(0);
        
        if let Some(conflict_app) = manager.check_conflict(&app_name, display_port)? {
            if resolve_conflicts {
                let new_port = manager.resolve_conflict(display_port)?;
                if dry_run {
                    println!("Would register: {} -> port {} (conflict with '{}', auto-assigned from {})",
                        app_name, new_port, conflict_app, display_port);
                } else {
                    let resolved_config = if display_port >= 8000 {
                        PortConfig::new().with_https(new_port)
                    } else {
                        PortConfig::new().with_http(new_port)
                    };
                    
                    manager.register(&app_name, &resolved_config, &config_file.project_path)?;
                    ConfigManager::write_to_path(&config_file.project_path, &resolved_config)?;
                    println!("Registered: {} -> port {} (was {}, conflicted with '{}')",
                        app_name, new_port, display_port, conflict_app);
                    imported += 1;
                }
            } else {
                if dry_run {
                    println!("CONFLICT: {} wants port {} but it's used by '{}'",
                        app_name, display_port, conflict_app);
                } else {
                    println!("CONFLICT: {} wants port {} but it's used by '{}' - skipping",
                        app_name, display_port, conflict_app);
                }
                skipped += 1;
            }
            continue;
        }
        
        if dry_run {
            let mut port_info = String::new();
            if let Some(http) = ports.http_port {
                port_info.push_str(&format!("HTTP: {}", http));
            }
            if let Some(https) = ports.https_port {
                if !port_info.is_empty() {
                    port_info.push_str(", ");
                }
                port_info.push_str(&format!("HTTPS: {}", https));
            }
            println!("Would register: {} -> {} at {}",
                app_name, port_info, config_file.project_path.display());
        } else {
            manager.register(&app_name, &ports, &config_file.project_path)?;
            println!("Registered: {} -> {}", app_name, ports.http_port.unwrap_or(0));
            imported += 1;
        }
    }
    
    if !dry_run {
        println!("\nImported: {}, Skipped: {}", imported, skipped);
    }
    
    Ok(())
}

fn cmd_next_port(start: Option<u16>, port_type: String) -> Result<()> {
    let manager = PortManager::new()?;
    
    match port_type.as_str() {
        "aligned" | "both" => {
            let (http, https) = manager.find_aligned_ports()?;
            println!("HTTP:  {}", http);
            println!("HTTPS: {}", https);
        }
        _ => {
            let port = manager.find_next_port(start.unwrap_or(0), &port_type)?;
            println!("{}", port);
        }
    }
    
    Ok(())
}

fn cmd_scan(path: Option<PathBuf>) -> Result<()> {
    let root_path = path.unwrap_or_else(|| std::env::current_dir().unwrap());
    let scanner = Scanner::new();
    let configs = scanner.discover_configs(&root_path)?;
    
    println!("Found {} projects:\n", configs.len());
    
    if configs.is_empty() {
        println!("No projects with config/local.toml found");
        return Ok(());
    }
    
    println!("{:<30} {:<20} {}", "Project", "Ports", "Path");
    println!("{}", "-".repeat(80));
    
    let mut projects = Vec::new();
    let mut no_port_projects = Vec::new();
    
    for config_file in configs {
        let app_name = config_file.get_app_name()?;
        let path_display = config_file.project_path.display().to_string();
        
        match config_file.read_ports() {
            Ok(ports) => {
                let mut port_str = String::new();
                if let Some(http) = ports.http_port {
                    port_str.push_str(&format!("{}", http));
                }
                if let Some(https) = ports.https_port {
                    if !port_str.is_empty() {
                        port_str.push_str(", ");
                    }
                    port_str.push_str(&format!("{} (HTTPS)", https));
                }
                
                if !port_str.is_empty() {
                    projects.push((app_name, port_str, path_display));
                } else {
                    no_port_projects.push((app_name, path_display));
                }
            }
            Err(_) => {
                no_port_projects.push((app_name, path_display));
            }
        }
    }
    
    projects.sort_by(|a, b| a.0.cmp(&b.0));
    
    for (app, ports, path) in projects {
        println!("{:<30} {:<20} {}", app, ports, path);
    }
    
    if !no_port_projects.is_empty() {
        println!("\nProjects without configured ports:");
        for (app, path) in no_port_projects {
            println!("  {} - {}", app, path);
        }
    }
    
    Ok(())
}

fn cmd_compact(dry_run: bool, maintain_alignment: bool) -> Result<()> {
    let manager = PortManager::new()?;
    let changes = manager.compact(maintain_alignment, dry_run)?;
    
    if changes.is_empty() {
        println!("No compaction needed - ports are already optimally assigned");
        return Ok(());
    }
    
    if dry_run {
        println!("Compaction preview (no changes will be made):\n");
    } else {
        println!("Compacting port assignments...\n");
    }
    
    println!("{:<40} {:<20} {:<20}", "Application", "Current Ports", "New Ports");
    println!("{}", "-".repeat(80));
    
    for change in &changes {
        println!("{:<40} {:<20} {:<20}",
            change.app,
            change.format_old_ports(),
            change.format_new_ports()
        );
    }
    
    println!("\n{} applications will be updated", changes.len());
    
    if !dry_run {
        println!("\nCompaction complete! Run 'devy sync' to update config files.");
    }
    
    Ok(())
}