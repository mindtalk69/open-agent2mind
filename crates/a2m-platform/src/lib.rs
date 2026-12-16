//! Process ownership, UTF-8 streams, local/remote paths and SSH discovery.
//! No UI runtime or application-directory policy is required.

mod command;
mod decoder;
mod path;
mod run;
mod ssh;

pub use command::command_for;
pub use decoder::OutputDecoder;
pub use path::{LocalPath, RemotePath};
pub use run::RunHandle;
pub use ssh::{find_ssh, ssh_agent_available};
pub use which::Error as ResolveError;

use std::ffi::OsStr;
use std::path::PathBuf;

/// Resolve a program using an explicit PATH, or the caller's PATH when `None`.
/// Windows extension lookup follows PATHEXT, including npm `.cmd` shims.
pub fn resolve_program(name: &str, path_env: Option<&OsStr>) -> Result<PathBuf, ResolveError> {
    match path_env {
        Some(paths) => which::which_in(
            name,
            Some(paths),
            std::env::current_dir()
                .map_err(|_| ResolveError::CannotGetCurrentDirAndPathListEmpty)?,
        ),
        None => which::which(name),
    }
}

#[cfg(test)]
mod test_support;
