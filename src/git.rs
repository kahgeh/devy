use anyhow::Result;
use std::path::Path;
use std::process::Command;

#[derive(Debug, Clone)]
pub struct GitInfo {
    pub root: String,
    pub is_worktree: bool,
    pub worktree_branch: Option<String>,
}

impl GitInfo {
    pub fn from_path(path: &Path) -> Result<Option<Self>> {
        let git_dir = Self::get_git_dir(path)?;
        let Some(git_dir) = git_dir else {
            return Ok(None);
        };
        
        let is_worktree = git_dir.contains("/worktrees/");
        let root = Self::get_root(path, is_worktree)?;
        let Some(root) = root else {
            return Ok(None);
        };
        
        let worktree_branch = if is_worktree {
            Self::get_current_branch(path).or_else(|| {
                path.file_name()
                    .and_then(|n| n.to_str())
                    .map(|s| s.to_string())
            })
        } else {
            None
        };
        
        Ok(Some(Self {
            root,
            is_worktree,
            worktree_branch,
        }))
    }
    
    fn get_git_dir(path: &Path) -> Result<Option<String>> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .arg("rev-parse")
            .arg("--git-dir")
            .output()?;
        
        if !output.status.success() {
            return Ok(None);
        }
        
        Ok(Some(String::from_utf8_lossy(&output.stdout).trim().to_string()))
    }
    
    fn get_root(path: &Path, is_worktree: bool) -> Result<Option<String>> {
        let command = if is_worktree {
            "rev-parse"
        } else {
            "rev-parse"
        };
        
        let arg = if is_worktree {
            "--git-common-dir"
        } else {
            "--show-toplevel"
        };
        
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .arg(command)
            .arg(arg)
            .output()?;
        
        if !output.status.success() {
            return Ok(None);
        }
        
        Ok(Some(String::from_utf8_lossy(&output.stdout).trim().to_string()))
    }
    
    pub fn get_current_branch(path: &Path) -> Option<String> {
        let output = Command::new("git")
            .arg("-C")
            .arg(path)
            .arg("branch")
            .arg("--show-current")
            .output()
            .ok()?;
        
        if !output.status.success() {
            return None;
        }
        
        let branch = String::from_utf8_lossy(&output.stdout).trim().to_string();
        if branch.is_empty() {
            return None;
        }
        
        Some(branch)
    }
    
    pub fn get_base_name(path: &Path) -> String {
        path.file_name()
            .and_then(|n| n.to_str())
            .unwrap_or("unknown")
            .to_string()
    }
}