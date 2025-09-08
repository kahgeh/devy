# Devy - Development Port Manager

A command-line tool for managing local development port assignments across multiple projects.

note: written by claude code with minimal human supervision.

## Features

- **Centralized Port Registry**: Track all port allocations in a single database
- **Automatic Port Assignment**: Auto-assign aligned HTTP/HTTPS port pairs
- **Git Worktree Support**: Handle branch-specific configurations
- **Port Conflict Detection**: Identify and resolve port conflicts automatically
- **Config File Integration**: Read from and write to `config/local.toml` files
- **Bulk Operations**: Import existing projects or sync registry to configs

## Installation

```bash
# Build from source
cargo build --release

# Copy to your bin directory
cp target/release/devy ~/bin/
```

## Quick Start

```bash
# Register a port for current project
devy register myapp 8080

# Auto-assign aligned HTTP/HTTPS ports
devy register myapp --aligned

# Query port for current project
devy query

# List all registered ports
devy list

# Import all projects from a directory
devy sync --import --path ~/Dev

# Sync registry to config files
devy sync
```

## Commands

### Core Commands

#### `register <app> [port]`
Register a port for an application.

```bash
# Manual port assignment
devy register myapp 8080

# Auto-assign aligned ports (e.g., 7001 and 8001)
devy register myapp --aligned

# Register for a specific path
devy register myapp 8080 --path /path/to/project
```

#### `query`
Query the port configuration for a project.

```bash
# Query current directory
devy query

# Query specific path
devy query --path /path/to/project
```

#### `list`
Display all registered port assignments.

```bash
devy list
```

#### `remove <app>`
Remove a port registration.

```bash
devy remove myapp
```

### Sync Operations

#### `sync`
Sync ports between registry and config files.

```bash
# Export mode: Update config files from registry
devy sync

# Import mode: Discover and register all configs
devy sync --import

# Import with conflict resolution
devy sync --import --resolve-conflicts

# Dry run to preview changes
devy sync --dry-run
```

#### `scan`
Scan directories for projects and their port configurations.

```bash
# Scan current directory
devy scan

# Scan specific directory
devy scan --path ~/Dev
```

### Port Management

#### `next-port`
Find the next available port.

```bash
# Next available HTTP port (7000+)
devy next-port

# Next available HTTPS port (8000+)
devy next-port --port-type https

# Get aligned HTTP/HTTPS pair
devy next-port --port-type aligned
```

#### `compact`
Reorganize port assignments to eliminate gaps.

```bash
# Preview compaction
devy compact --dry-run

# Compact while maintaining HTTP/HTTPS alignment
devy compact --maintain-alignment
```

### Database Management

#### `init`
Initialize a new local database.

```bash
# Create local registry.db
devy init

# Force recreate existing database
devy init --force
```

#### `db-path`
Show the current database location.

```bash
devy db-path
```

## Configuration

### Database Location

By default, devy stores its database at:
- macOS: `~/Library/Application Support/devy/registry.db`
- Linux: `~/.config/devy/registry.db`

You can override this with the `DEVY_DB` environment variable:

```bash
export DEVY_DB=/path/to/custom/registry.db
```

### Config File Format

Devy reads and writes port configurations to `config/local.toml`:

```toml
[server]
port = 7001
https_port = 8001
```

For Git worktrees, it also supports branch-specific configs:
- `config/local_<branch>.toml`

## Port Allocation Strategy

### Default Port Ranges
- **HTTP**: 7000-7999
- **HTTPS**: 8000-8999

### Aligned Ports
Aligned ports maintain consistent numbering between HTTP and HTTPS:
- HTTP: 7001 ↔ HTTPS: 8001
- HTTP: 7002 ↔ HTTPS: 8002

### Port Type Detection
- Ports < 8000: Treated as HTTP
- Ports ≥ 8000: Treated as HTTPS

## Git Worktree Support

Devy automatically detects Git worktrees and handles them intelligently:

- Worktree apps are named as `repository:branch`
- Each worktree can have its own port assignment
- Supports branch-specific config files

## Examples

### Initial Setup

```bash
# Import all existing projects
cd ~/Dev
devy sync --import --dry-run  # Preview
devy sync --import --resolve-conflicts  # Import with conflict resolution

# View all registered ports
devy list
```

### Daily Development

```bash
# Start a new project
cd my-new-project
devy register my-new-project  # Auto-assigns aligned ports

# Check project's port
devy query

# Update config file
devy sync
```

### Team Coordination

```bash
# Use a shared database
export DEVY_DB=/shared/team/registry.db

# Import team projects
devy sync --import --path /shared/projects

# Compact port assignments
devy compact --maintain-alignment
```

### Project-Specific Database

```bash
# Create project-specific database
cd my-project
devy init
export DEVY_DB=$(pwd)/registry.db

# Import project's configs
devy sync --import

# Commit registry.db to version control
git add registry.db
git commit -m "Add port registry"
```

## Architecture

Devy is built with a clean, modular architecture:

- **Database Layer**: SQLite for persistent storage
- **Port Manager**: Core port allocation and conflict resolution
- **Config Manager**: TOML file reading and writing
- **Scanner**: Recursive directory traversal with gitignore support
- **Git Integration**: Worktree detection and branch handling

## Contributing

Contributions are welcome! Please feel free to submit issues or pull requests.

## License

MIT
