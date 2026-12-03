use crate::{
    application::{contracts::CommandResult, snapshot::Platform},
    domain::shared::DomainError,
};
use std::fmt;
use std::future::Future;

#[derive(Debug, Clone)]
pub enum ApplicationError {
    Domain(DomainError),
    Infrastructure(String),
    IdempotencyConflict,
    InvalidSnapshot(String),
}
impl fmt::Display for ApplicationError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Domain(error) => error.fmt(f),
            Self::Infrastructure(message) | Self::InvalidSnapshot(message) => message.fmt(f),
            Self::IdempotencyConflict => write!(f, "幂等键已用于不同的请求"),
        }
    }
}
impl std::error::Error for ApplicationError {}
impl From<DomainError> for ApplicationError {
    fn from(error: DomainError) -> Self {
        Self::Domain(error)
    }
}
pub type ApplicationResult<T> = Result<T, ApplicationError>;

#[derive(Clone)]
pub struct Receipt {
    pub key: String,
    pub payload_hash: String,
    pub result: CommandResult,
}

pub(crate) trait WorkspaceRepository: Clone + Send + Sync + 'static {
    type Transaction: UnitOfWork;
    fn snapshot(&self) -> impl Future<Output = ApplicationResult<Platform>> + Send;
    fn begin(&self) -> impl Future<Output = ApplicationResult<Self::Transaction>> + Send;
}

pub(crate) trait UnitOfWork: Send {
    fn state(&self) -> &Platform;
    fn state_mut(&mut self) -> &mut Platform;
    fn receipt(
        &mut self,
        key: &str,
    ) -> impl Future<Output = ApplicationResult<Option<Receipt>>> + Send;
    fn save_receipt(
        &mut self,
        receipt: Receipt,
    ) -> impl Future<Output = ApplicationResult<()>> + Send;
    fn commit(self) -> impl Future<Output = ApplicationResult<()>> + Send;
}
