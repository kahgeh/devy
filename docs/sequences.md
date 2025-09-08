# Devy CLI Sequence Diagrams

## Port Registration Flow

```mermaid
sequenceDiagram
    participant User
    participant CLI
    participant PortManager
    participant GitInfo
    participant Database
    participant ConfigManager

    User->>CLI: devy register app [port]
    CLI->>PortManager: register(app, port, path)
    PortManager->>GitInfo: from_path(path)
    GitInfo-->>PortManager: git info (root, branch, is_worktree)
    PortManager->>PortManager: build_app_name()
    
    alt Port conflict check
        PortManager->>Database: check_conflict(port)
        Database-->>PortManager: conflict status
    end
    
    PortManager->>Database: insert_or_update(entry)
    Database-->>PortManager: success
    
    CLI->>ConfigManager: write_to_path(path, ports)
    ConfigManager->>ConfigManager: update/create config
    ConfigManager-->>CLI: success
    
    CLI-->>User: Registered port X for app
```

## Query Port Flow

```mermaid
sequenceDiagram
    participant User
    participant CLI
    participant PortManager
    participant Database
    participant GitInfo
    participant ConfigManager

    User->>CLI: devy query [path]
    CLI->>PortManager: query_by_path(path)
    
    PortManager->>Database: get_by_path(path)
    
    alt Entry found in DB
        Database-->>PortManager: PortEntry
        PortManager-->>CLI: PortEntry
        CLI-->>User: Display port info
    else No entry in DB
        Database-->>PortManager: None
        PortManager->>GitInfo: from_path(path)
        GitInfo-->>PortManager: git info
        
        alt Git root found
            PortManager->>Database: get_by_git_root(root)
            Database-->>PortManager: PortEntry/None
        end
        
        PortManager-->>CLI: PortEntry/None
        
        alt No DB entry
            CLI->>ConfigManager: read_from_path(path)
            ConfigManager-->>CLI: PortConfig/Error
            CLI-->>User: Display config ports or "No port configured"
        else DB entry found
            CLI-->>User: Display port info
        end
    end
```

## Bulk Sync Flow

```mermaid
sequenceDiagram
    participant User
    participant CLI
    participant Scanner
    participant PortManager
    participant Database
    participant ConfigManager

    User->>CLI: devy bulk-sync [options]
    CLI->>Scanner: discover_configs(root)
    
    loop For each directory
        Scanner->>Scanner: check_for_config()
        Scanner->>Scanner: check gitignore
        Scanner->>Scanner: add subdirs
    end
    
    Scanner-->>CLI: List of ConfigFiles
    
    loop For each ConfigFile
        CLI->>ConfigFile: get_app_name()
        ConfigFile->>GitInfo: from_path()
        GitInfo-->>ConfigFile: git info
        ConfigFile-->>CLI: app name
        
        CLI->>ConfigFile: read_ports()
        ConfigFile-->>CLI: PortConfig
        
        CLI->>PortManager: check_conflict(app, port)
        PortManager->>Database: get_conflicting_app()
        Database-->>PortManager: conflict/none
        
        alt Conflict exists
            alt Resolve conflicts enabled
                CLI->>PortManager: resolve_conflict(port)
                PortManager-->>CLI: new_port
                CLI->>PortManager: register(app, new_port, path)
                CLI->>ConfigManager: write_to_path(path, new_port)
            else Skip on conflict
                CLI->>CLI: skip entry
            end
        else No conflict
            CLI->>PortManager: register(app, ports, path)
            PortManager->>Database: insert_or_update()
        end
    end
    
    CLI-->>User: Imported: X, Skipped: Y
```

## Aligned Port Assignment Flow

```mermaid
sequenceDiagram
    participant User
    participant CLI
    participant PortManager
    participant Database

    User->>CLI: devy register app --aligned
    CLI->>PortManager: register_aligned(app, path)
    
    PortManager->>PortManager: find_aligned_ports()
    
    loop Find available aligned pair
        Note over PortManager: offset = 0 to 999
        PortManager->>Database: is_port_registered(7000+offset)
        PortManager->>Database: is_port_registered(8000+offset)
        PortManager->>PortManager: is_port_available(7000+offset)
        PortManager->>PortManager: is_port_available(8000+offset)
        
        alt Both ports available
            Note over PortManager: Found aligned pair
        else Continue searching
            Note over PortManager: offset++
        end
    end
    
    PortManager->>Database: insert_or_update(entry)
    PortManager-->>CLI: (http_port, https_port)
    
    CLI->>ConfigManager: write_to_path(path, ports)
    CLI-->>User: Registered HTTP: 7XXX, HTTPS: 8XXX
```

## Port Compaction Flow

```mermaid
sequenceDiagram
    participant User
    participant CLI
    participant PortManager
    participant Database

    User->>CLI: devy compact [options]
    CLI->>PortManager: compact(maintain_alignment, dry_run)
    
    PortManager->>Database: list_all()
    Database-->>PortManager: All entries
    
    alt Maintain alignment
        PortManager->>PortManager: compact_aligned(entries)
        
        loop For each entry (sorted by min port)
            PortManager->>PortManager: find_next_aligned_offset()
            Note over PortManager: Check availability
            PortManager->>PortManager: Create CompactChange
        end
    else Tight packing
        PortManager->>PortManager: compact_tight(entries)
        
        loop For each entry (sorted by app name)
            PortManager->>PortManager: find_next_available()
            Note over PortManager: Sequential assignment
            PortManager->>PortManager: Create CompactChange
        end
    end
    
    alt Not dry run
        loop For each change
            PortManager->>Database: insert_or_update(updated_entry)
        end
    end
    
    PortManager-->>CLI: List of CompactChanges
    CLI-->>User: Display changes table
```

## Scan Projects Flow

```mermaid
sequenceDiagram
    participant User
    participant CLI
    participant Scanner
    participant ConfigFile
    participant GitInfo

    User->>CLI: devy scan [path]
    CLI->>Scanner: discover_configs(root)
    
    Scanner->>Scanner: Recursive directory traversal
    Scanner-->>CLI: List of ConfigFiles
    
    loop For each ConfigFile
        CLI->>ConfigFile: get_app_name()
        ConfigFile->>GitInfo: from_path(project_path)
        GitInfo-->>ConfigFile: git info
        ConfigFile->>ConfigFile: Build app name with worktree
        ConfigFile-->>CLI: app name
        
        CLI->>ConfigFile: read_ports()
        
        alt Ports configured
            ConfigFile-->>CLI: PortConfig
            CLI->>CLI: Add to projects list
        else No ports
            ConfigFile-->>CLI: Error
            CLI->>CLI: Add to no_port_projects
        end
    end
    
    CLI->>CLI: Sort projects by app name
    CLI-->>User: Display projects table
    CLI-->>User: Display no-port projects
```

## Database Initialization Flow

```mermaid
sequenceDiagram
    participant User
    participant CLI
    participant Database

    User->>CLI: devy init [--force]
    
    alt Database exists
        alt Force flag set
            CLI->>Database: Remove existing
            CLI->>Database: init_local()
        else No force flag
            CLI-->>User: Error: Database exists
        end
    else Database doesn't exist
        CLI->>Database: init_local()
    end
    
    Database->>Database: Create registry.db
    Database->>Database: Create tables
    Database->>Database: Create indexes
    Database-->>CLI: Success with path
    
    CLI-->>User: Database initialized
    CLI-->>User: export DEVY_DB=...
```