use super::{
    contracts::{Command, CommandResult},
    ports::*,
    snapshot::Platform,
    workflows,
};
use sha2::{Digest, Sha256};

#[derive(Clone)]
pub(crate) struct PlatformService<R: WorkspaceRepository> {
    repository: R,
}

impl<R: WorkspaceRepository> PlatformService<R> {
    pub fn new(repository: R) -> Self {
        Self { repository }
    }
    pub async fn snapshot(&self) -> ApplicationResult<Platform> {
        let snapshot = self.repository.snapshot().await?;
        snapshot
            .validate()
            .map_err(ApplicationError::InvalidSnapshot)?;
        Ok(snapshot)
    }
    pub async fn execute(&self, key: &str, command: Command) -> ApplicationResult<CommandResult> {
        let payload = serde_json::to_string(&command).expect("validated command is serializable");
        let hash = format!("{:x}", Sha256::digest(payload.as_bytes()));
        let mut tx = self.repository.begin().await?;
        tx.state()
            .validate()
            .map_err(ApplicationError::InvalidSnapshot)?;
        if let Some(receipt) = tx.receipt(key).await? {
            if receipt.payload_hash != hash {
                return Err(ApplicationError::IdempotencyConflict);
            }
            let mut result = receipt.result;
            result.replayed = true;
            // A replay is read-only; dropping the unit of work releases its lock.
            return Ok(result);
        }
        let (message, entity_id) = workflows::apply(tx.state_mut(), command)?;
        tx.state_mut().revision += 1;
        tx.state()
            .validate()
            .map_err(ApplicationError::InvalidSnapshot)?;
        let result = CommandResult {
            revision: tx.state().revision,
            message,
            entity_id,
            replayed: false,
        };
        tx.save_receipt(Receipt {
            key: key.into(),
            payload_hash: hash,
            result: result.clone(),
        })
        .await?;
        tx.commit().await?;
        Ok(result)
    }
    pub async fn tick(&self) -> ApplicationResult<Option<u64>> {
        let mut tx = self.repository.begin().await?;
        tx.state()
            .validate()
            .map_err(ApplicationError::InvalidSnapshot)?;
        if !workflows::tick(tx.state_mut())? {
            return Ok(None);
        }
        tx.state_mut().revision += 1;
        tx.state()
            .validate()
            .map_err(ApplicationError::InvalidSnapshot)?;
        let revision = tx.state().revision;
        tx.commit().await?;
        Ok(Some(revision))
    }
}
