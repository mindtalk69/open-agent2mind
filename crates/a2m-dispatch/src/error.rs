#[derive(Debug, thiserror::Error)]
pub enum DispatchError {
    #[error("not inside a git repository")]
    NotGitRepo,
    #[error("invalid duration '{0}'")]
    BadDuration(String),
    #[error("{0}")]
    Refused(String),
    #[error(transparent)]
    Io(#[from] std::io::Error),
    #[error("{0}")]
    Git(String),
}
