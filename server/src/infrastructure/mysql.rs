use crate::application::{ports::*, snapshot::Platform};
use sqlx::{MySql, MySqlPool, Row, Transaction};

#[derive(Clone)]
pub(crate) struct MySqlWorkspaceRepository {
    pool: MySqlPool,
}

pub(crate) struct MySqlUnitOfWork {
    tx: Transaction<'static, MySql>,
    state: Platform,
}

impl MySqlWorkspaceRepository {
    pub async fn open(url: &str) -> ApplicationResult<Self> {
        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .max_connections(5)
            .connect(url)
            .await
            .map_err(db_error)?;
        sqlx::query("CREATE TABLE IF NOT EXISTS platform_state (id INT PRIMARY KEY, document JSON NOT NULL)").execute(&pool).await.map_err(db_error)?;
        sqlx::query("CREATE TABLE IF NOT EXISTS command_receipts (idempotency_key VARCHAR(128) PRIMARY KEY, payload_hash VARCHAR(64) NOT NULL, result JSON NOT NULL)").execute(&pool).await.map_err(db_error)?;
        sqlx::query("INSERT IGNORE INTO platform_state (id, document) VALUES (1, ?)")
            .bind(serialize(&super::seed::seed())?)
            .execute(&pool)
            .await
            .map_err(db_error)?;
        Ok(Self { pool })
    }
}

impl WorkspaceRepository for MySqlWorkspaceRepository {
    type Transaction = MySqlUnitOfWork;
    async fn snapshot(&self) -> ApplicationResult<Platform> {
        let raw: String =
            sqlx::query_scalar("SELECT CAST(document AS CHAR) FROM platform_state WHERE id=1")
                .fetch_one(&self.pool)
                .await
                .map_err(db_error)?;
        deserialize(&raw)
    }
    async fn begin(&self) -> ApplicationResult<Self::Transaction> {
        let mut tx = self.pool.begin().await.map_err(db_error)?;
        // The compatibility snapshot keeps the original workspace-wide lock.
        let raw: String = sqlx::query_scalar(
            "SELECT CAST(document AS CHAR) FROM platform_state WHERE id=1 FOR UPDATE",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        let state = deserialize(&raw)?;
        Ok(MySqlUnitOfWork { tx, state })
    }
}

impl UnitOfWork for MySqlUnitOfWork {
    fn state(&self) -> &Platform {
        &self.state
    }
    fn state_mut(&mut self) -> &mut Platform {
        &mut self.state
    }
    async fn receipt(&mut self, key: &str) -> ApplicationResult<Option<Receipt>> {
        let row=sqlx::query("SELECT payload_hash, CAST(result AS CHAR) AS result FROM command_receipts WHERE idempotency_key=?")
            .bind(key).fetch_optional(&mut *self.tx).await.map_err(db_error)?;
        row.map(|row| {
            Ok(Receipt {
                key: key.into(),
                payload_hash: row.get("payload_hash"),
                result: deserialize(&row.get::<String, _>("result"))?,
            })
        })
        .transpose()
    }
    async fn save_receipt(&mut self, receipt: Receipt) -> ApplicationResult<()> {
        sqlx::query(
            "INSERT INTO command_receipts (idempotency_key,payload_hash,result) VALUES (?,?,?)",
        )
        .bind(receipt.key)
        .bind(receipt.payload_hash)
        .bind(serialize(&receipt.result)?)
        .execute(&mut *self.tx)
        .await
        .map_err(db_error)?;
        Ok(())
    }
    async fn commit(mut self) -> ApplicationResult<()> {
        sqlx::query("UPDATE platform_state SET document=? WHERE id=1")
            .bind(serialize(&self.state)?)
            .execute(&mut *self.tx)
            .await
            .map_err(db_error)?;
        self.tx.commit().await.map_err(db_error)?;
        Ok(())
    }
}

fn serialize<T: serde::Serialize>(value: &T) -> ApplicationResult<String> {
    serde_json::to_string(value)
        .map_err(|_| ApplicationError::InvalidSnapshot("持久化快照序列化失败".into()))
}
fn deserialize<T: serde::de::DeserializeOwned>(raw: &str) -> ApplicationResult<T> {
    serde_json::from_str(raw)
        .map_err(|_| ApplicationError::InvalidSnapshot("持久化快照或幂等记录格式无效".into()))
}
fn db_error(error: sqlx::Error) -> ApplicationError {
    tracing::error!(error=%error,"database operation failed");
    ApplicationError::Infrastructure("数据库暂不可用；未使用演示数据覆盖当前状态".into())
}
