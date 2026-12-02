use crate::{domain, model::*};
use sha2::{Digest, Sha256};
use sqlx::{MySqlPool, Row};

#[derive(Clone)]
pub struct Store(pub MySqlPool);

impl Store {
    pub async fn open(url: &str) -> Result<Self, sqlx::Error> {
        let pool = sqlx::mysql::MySqlPoolOptions::new()
            .max_connections(5)
            .connect(url)
            .await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS platform_state (id INT PRIMARY KEY, document JSON NOT NULL)").execute(&pool).await?;
        sqlx::query("CREATE TABLE IF NOT EXISTS command_receipts (idempotency_key VARCHAR(128) PRIMARY KEY, payload_hash VARCHAR(64) NOT NULL, result JSON NOT NULL)").execute(&pool).await?;
        sqlx::query("INSERT IGNORE INTO platform_state (id, document) VALUES (1, ?)")
            .bind(serde_json::to_string(&domain::seed()).unwrap())
            .execute(&pool)
            .await?;
        Ok(Self(pool))
    }

    pub async fn snapshot(&self) -> Result<Platform, String> {
        let raw: String =
            sqlx::query_scalar("SELECT CAST(document AS CHAR) FROM platform_state WHERE id=1")
                .fetch_one(&self.0)
                .await
                .map_err(db_error)?;
        serde_json::from_str(&raw).map_err(|_| "持久化快照格式无效".into())
    }

    pub async fn command(&self, key: &str, command: Command) -> Result<CommandResult, String> {
        let payload = serde_json::to_string(&command).unwrap();
        let hash = format!("{:x}", Sha256::digest(payload.as_bytes()));
        let mut tx = self.0.begin().await.map_err(db_error)?;
        // A row lock serializes simulator ticks and commands across processes.
        let raw: String = sqlx::query_scalar(
            "SELECT CAST(document AS CHAR) FROM platform_state WHERE id=1 FOR UPDATE",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        if let Some(receipt)=sqlx::query("SELECT payload_hash, CAST(result AS CHAR) AS result FROM command_receipts WHERE idempotency_key=?").bind(key).fetch_optional(&mut *tx).await.map_err(db_error)? {
            if receipt.get::<String,_>("payload_hash")!=hash {return Err("幂等键已用于不同的请求".into());}
            let mut result:CommandResult=serde_json::from_str(&receipt.get::<String,_>("result")).map_err(|_|"幂等记录格式无效")?;
            result.replayed=true;
            tx.commit().await.map_err(db_error)?;
            return Ok(result);
        }
        let mut state: Platform = serde_json::from_str(&raw).map_err(|_| "快照格式无效")?;
        let (message, entity_id) = domain::apply(&mut state, command)?;
        state.revision += 1;
        let result = CommandResult {
            revision: state.revision,
            message,
            entity_id,
            replayed: false,
        };
        sqlx::query("UPDATE platform_state SET document=? WHERE id=1")
            .bind(serde_json::to_string(&state).unwrap())
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        sqlx::query(
            "INSERT INTO command_receipts (idempotency_key,payload_hash,result) VALUES (?,?,?)",
        )
        .bind(key)
        .bind(hash)
        .bind(serde_json::to_string(&result).unwrap())
        .execute(&mut *tx)
        .await
        .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(result)
    }

    pub async fn tick(&self) -> Result<Option<u64>, String> {
        let mut tx = self.0.begin().await.map_err(db_error)?;
        let raw: String = sqlx::query_scalar(
            "SELECT CAST(document AS CHAR) FROM platform_state WHERE id=1 FOR UPDATE",
        )
        .fetch_one(&mut *tx)
        .await
        .map_err(db_error)?;
        let mut state: Platform = serde_json::from_str(&raw).map_err(|_| "快照格式无效")?;
        if !domain::tick(&mut state) {
            tx.commit().await.map_err(db_error)?;
            return Ok(None);
        }
        state.revision += 1;
        sqlx::query("UPDATE platform_state SET document=? WHERE id=1")
            .bind(serde_json::to_string(&state).unwrap())
            .execute(&mut *tx)
            .await
            .map_err(db_error)?;
        tx.commit().await.map_err(db_error)?;
        Ok(Some(state.revision))
    }
}

fn db_error(error: sqlx::Error) -> String {
    tracing::error!(error=%error,"database operation failed");
    "数据库暂不可用；未使用演示数据覆盖当前状态".into()
}
