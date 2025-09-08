use std::path::PathBuf;

#[derive(Debug, Clone)]
pub struct PortEntry {
    pub app: String,
    pub http_port: Option<u16>,
    pub https_port: Option<u16>,
    pub path: PathBuf,
    pub git_root: Option<String>,
    pub worktree_name: Option<String>,
    pub is_worktree: bool,
}

impl PortEntry {
    pub fn new(app: String, path: PathBuf) -> Self {
        Self {
            app,
            http_port: None,
            https_port: None,
            path,
            git_root: None,
            worktree_name: None,
            is_worktree: false,
        }
    }

    pub fn with_ports(mut self, http: Option<u16>, https: Option<u16>) -> Self {
        self.http_port = http;
        self.https_port = https;
        self
    }

    pub fn with_git_info(mut self, root: Option<String>, worktree: Option<String>, is_worktree: bool) -> Self {
        self.git_root = root;
        self.worktree_name = worktree;
        self.is_worktree = is_worktree;
        self
    }

    pub fn format_ports(&self) -> String {
        let mut result = String::new();
        if let Some(h) = self.http_port {
            result.push_str(&format!("{}", h));
        }
        if let Some(s) = self.https_port {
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
}

#[derive(Debug, Clone)]
pub struct PortConfig {
    pub http_port: Option<u16>,
    pub https_port: Option<u16>,
}

impl PortConfig {
    pub fn new() -> Self {
        Self {
            http_port: None,
            https_port: None,
        }
    }

    pub fn with_http(mut self, port: u16) -> Self {
        self.http_port = Some(port);
        self
    }

    pub fn with_https(mut self, port: u16) -> Self {
        self.https_port = Some(port);
        self
    }
}