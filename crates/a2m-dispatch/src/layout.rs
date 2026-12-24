use std::{
    path::{Path, PathBuf},
    process::Command,
};

use crate::{env::Env, error::DispatchError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Layout {
    pub main_root: PathBuf,
    pub common_dir: PathBuf,
    pub wt_root: PathBuf,
}

impl Layout {
    pub fn discover(cwd: &Path, env: &Env) -> Result<Layout, DispatchError> {
        let output = Command::new("git")
            .current_dir(cwd)
            .args(["rev-parse", "--path-format=absolute", "--git-common-dir"])
            .output()?;
        if !output.status.success() {
            return Err(DispatchError::NotGitRepo);
        }
        let path =
            String::from_utf8(output.stdout).map_err(|e| DispatchError::Git(e.to_string()))?;
        let common_dir = PathBuf::from(path.trim_end_matches(['\r', '\n']));
        let main_root = common_dir
            .parent()
            .ok_or_else(|| DispatchError::Git("git common directory has no parent".to_owned()))?
            .to_path_buf();
        let wt_root = match env.get("AGENT_WT_ROOT") {
            Some(path) => PathBuf::from(path),
            None => {
                let parent = main_root
                    .parent()
                    .ok_or_else(|| DispatchError::Git("main checkout has no parent".to_owned()))?;
                let name = main_root.file_name().ok_or_else(|| {
                    DispatchError::Git("main checkout has no directory name".to_owned())
                })?;
                parent.join(".worktrees").join(name)
            }
        };
        Ok(Layout {
            main_root,
            common_dir,
            wt_root,
        })
    }

    pub fn slug(branch: &str) -> String {
        branch.replace('/', "-")
    }

    pub fn wt_path(&self, branch: &str) -> PathBuf {
        self.wt_root.join(Self::slug(branch))
    }

    pub fn dispatch_log(&self, branch: &str) -> PathBuf {
        self.wt_root
            .join(format!("{}.dispatch.log", Self::slug(branch)))
    }
}

pub fn state_dir(env: &Env) -> PathBuf {
    match env.get("AGENT2MIND_STATE") {
        Some(path) => PathBuf::from(path),
        None => dirs::home_dir()
            .unwrap_or_default()
            .join(".config/agent2mind"),
    }
}
