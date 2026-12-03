use chrono::Utc;
use uuid::Uuid;

pub type Position = [f64; 2];
pub type DomainResult<T> = Result<T, DomainError>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DomainError(pub String);

impl std::fmt::Display for DomainError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        self.0.fmt(f)
    }
}
impl std::error::Error for DomainError {}
impl From<&str> for DomainError {
    fn from(message: &str) -> Self {
        Self(message.into())
    }
}
impl From<String> for DomainError {
    fn from(message: String) -> Self {
        Self(message)
    }
}

pub fn id(prefix: &str) -> String {
    format!("{prefix}-{}", &Uuid::new_v4().simple().to_string()[..10])
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}
