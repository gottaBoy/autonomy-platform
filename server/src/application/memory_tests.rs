use super::{contracts::Command, ports::*, service::PlatformService, snapshot::Platform};
use crate::infrastructure::seed::seed;
use std::{collections::HashMap, sync::Arc};
use tokio::sync::{Mutex, OwnedMutexGuard};

#[derive(Clone)]
struct MemoryRepository(Arc<Mutex<Database>>);
struct Database {
    state: Platform,
    receipts: HashMap<String, Receipt>,
    commits: usize,
    fail_commit: bool,
    fail_receipt: bool,
}
struct MemoryTransaction {
    guard: OwnedMutexGuard<Database>,
    state: Platform,
    receipts: HashMap<String, Receipt>,
}
impl MemoryRepository {
    fn new() -> Self {
        Self(Arc::new(Mutex::new(Database {
            state: seed(),
            receipts: HashMap::new(),
            commits: 0,
            fail_commit: false,
            fail_receipt: false,
        })))
    }
}
impl WorkspaceRepository for MemoryRepository {
    type Transaction = MemoryTransaction;
    async fn snapshot(&self) -> ApplicationResult<Platform> {
        Ok(self.0.lock().await.state.clone())
    }
    async fn begin(&self) -> ApplicationResult<Self::Transaction> {
        let guard = self.0.clone().lock_owned().await;
        let state = guard.state.clone();
        let receipts = guard.receipts.clone();
        Ok(MemoryTransaction {
            guard,
            state,
            receipts,
        })
    }
}
impl UnitOfWork for MemoryTransaction {
    fn state(&self) -> &Platform {
        &self.state
    }
    fn state_mut(&mut self) -> &mut Platform {
        &mut self.state
    }
    async fn receipt(&mut self, key: &str) -> ApplicationResult<Option<Receipt>> {
        Ok(self.receipts.get(key).cloned())
    }
    async fn save_receipt(&mut self, receipt: Receipt) -> ApplicationResult<()> {
        if self.guard.fail_receipt {
            return Err(ApplicationError::Infrastructure(
                "injected receipt failure".into(),
            ));
        }
        self.receipts.insert(receipt.key.clone(), receipt);
        Ok(())
    }
    async fn commit(mut self) -> ApplicationResult<()> {
        if self.guard.fail_commit {
            return Err(ApplicationError::Infrastructure(
                "injected commit failure".into(),
            ));
        }
        self.guard.state = self.state;
        self.guard.receipts = self.receipts;
        self.guard.commits += 1;
        Ok(())
    }
}
fn json(snapshot: &Platform) -> serde_json::Value {
    serde_json::to_value(snapshot).unwrap()
}

#[tokio::test]
async fn repository_free_domain_failure_does_not_commit() {
    let repo = MemoryRepository::new();
    let app = PlatformService::new(repo.clone());
    let before = app.snapshot().await.unwrap();
    let result = app
        .execute(
            "bad-command",
            Command::CompleteOrder {
                order_id: before.orders[0].id.clone(),
            },
        )
        .await;
    assert!(matches!(result, Err(ApplicationError::Domain(_))));
    let db = repo.0.lock().await;
    assert_eq!(json(&db.state), json(&before));
    assert!(db.receipts.is_empty());
    assert_eq!(db.commits, 0);
}

#[tokio::test]
async fn receipt_and_commit_failures_roll_back_state_and_events() {
    for fail_receipt in [true, false] {
        let repo = MemoryRepository::new();
        let app = PlatformService::new(repo.clone());
        let before = app.snapshot().await.unwrap();
        {
            let mut db = repo.0.lock().await;
            db.fail_receipt = fail_receipt;
            db.fail_commit = !fail_receipt;
        }
        assert!(matches!(
            app.execute("retry-key", Command::SetSimulation { running: true })
                .await,
            Err(ApplicationError::Infrastructure(_))
        ));
        {
            let mut db = repo.0.lock().await;
            assert_eq!(json(&db.state), json(&before));
            assert!(db.receipts.is_empty());
            db.fail_receipt = false;
            db.fail_commit = false;
        }
        let result = app
            .execute("retry-key", Command::SetSimulation { running: true })
            .await
            .unwrap();
        assert!(!result.replayed);
        assert_eq!(result.revision, before.revision + 1);
    }
}

#[tokio::test]
async fn command_replay_is_read_only_and_conflict_is_typed() {
    let repo = MemoryRepository::new();
    let app = PlatformService::new(repo.clone());
    let first = app
        .execute("same-key", Command::SetSimulation { running: false })
        .await
        .unwrap();
    let snapshot = app.snapshot().await.unwrap();
    let second = app
        .execute("same-key", Command::SetSimulation { running: false })
        .await
        .unwrap();
    assert!(second.replayed);
    assert_eq!(first.revision, second.revision);
    assert_eq!(json(&snapshot), json(&app.snapshot().await.unwrap()));
    assert!(matches!(
        app.execute("same-key", Command::SetSimulation { running: true })
            .await,
        Err(ApplicationError::IdempotencyConflict)
    ));
    assert_eq!(repo.0.lock().await.commits, 1);
}

#[tokio::test]
async fn concurrent_commands_share_the_same_transaction_port() {
    let repo = MemoryRepository::new();
    let app = PlatformService::new(repo.clone());
    let mut tasks = vec![];
    for _ in 0..8 {
        let app = app.clone();
        tasks.push(tokio::spawn(async move {
            app.execute("one-request", Command::SetSimulation { running: false })
                .await
                .unwrap()
        }));
    }
    let mut committed = 0;
    for task in tasks {
        if !task.await.unwrap().replayed {
            committed += 1;
        }
    }
    assert_eq!(committed, 1);
    assert_eq!(repo.0.lock().await.commits, 1);
}

#[tokio::test]
async fn corrupt_snapshot_is_rejected_before_command_or_receipt_commit() {
    let repo = MemoryRepository::new();
    let app = PlatformService::new(repo.clone());
    repo.0.lock().await.state.sessions[0].order_id = "missing-order".into();
    assert!(matches!(
        app.snapshot().await,
        Err(ApplicationError::InvalidSnapshot(_))
    ));
    assert!(matches!(
        app.execute("bad-state", Command::SetSimulation { running: false })
            .await,
        Err(ApplicationError::InvalidSnapshot(_))
    ));
    let db = repo.0.lock().await;
    assert_eq!(db.commits, 0);
    assert!(db.receipts.is_empty());
}

#[tokio::test]
async fn simulator_transaction_and_ack_events_are_atomic() {
    let repo = MemoryRepository::new();
    let app = PlatformService::new(repo.clone());
    assert_eq!(app.tick().await.unwrap(), None);
    app.execute("start", Command::SetSimulation { running: true })
        .await
        .unwrap();
    let before = app.snapshot().await.unwrap();
    repo.0.lock().await.fail_commit = true;
    assert!(app.tick().await.is_err());
    assert_eq!(json(&before), json(&app.snapshot().await.unwrap()));
    repo.0.lock().await.fail_commit = false;
    app.tick().await.unwrap();
    app.tick().await.unwrap();
    let after = app.snapshot().await.unwrap();
    assert!(after.tasks.iter().all(|t| t.state() == "acked"));
    assert_eq!(after.events.iter().filter(|e| e.kind == "ack").count(), 2);
}

fn router(repo: MemoryRepository) -> (axum::Router, tokio::sync::watch::Receiver<u64>) {
    let (revision, rx) = tokio::sync::watch::channel(1);
    (
        crate::interfaces::http::router(crate::interfaces::http::AppState {
            service: PlatformService::new(repo),
            revision,
            origins: vec!["http://localhost:5178".into()],
        }),
        rx,
    )
}
async fn post(
    router: axum::Router,
    key: &str,
    body: &str,
) -> (axum::http::StatusCode, serde_json::Value) {
    use http_body_util::BodyExt;
    use tower::ServiceExt;
    let response = router
        .oneshot(
            axum::http::Request::builder()
                .method("POST")
                .uri("/api/v1/commands")
                .header("content-type", "application/json")
                .header("x-platform-intent", "local-simulator")
                .header("idempotency-key", key)
                .body(axum::body::Body::from(body.to_string()))
                .unwrap(),
        )
        .await
        .unwrap();
    let status = response.status();
    let bytes = response.into_body().collect().await.unwrap().to_bytes();
    (status, serde_json::from_slice(&bytes).unwrap())
}

#[tokio::test]
async fn http_adapter_uses_typed_failure_and_publishes_only_after_commit() {
    let repo = MemoryRepository::new();
    let (router, rx) = router(repo.clone());
    repo.0.lock().await.fail_commit = true;
    let (status, body) = post(
        router.clone(),
        "request-key-0001",
        r#"{"type":"set_simulation","running":true}"#,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::SERVICE_UNAVAILABLE);
    assert_eq!(body["error"], "injected commit failure");
    assert_eq!(*rx.borrow(), 1);
    assert!(!rx.has_changed().unwrap());
    repo.0.lock().await.fail_commit = false;
    let (status, first) = post(
        router.clone(),
        "request-key-0001",
        r#"{"type":"set_simulation","running":true}"#,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(*rx.borrow(), first["revision"].as_u64().unwrap());
    let (status, replay) = post(
        router,
        "request-key-0001",
        r#"{"type":"set_simulation","running":true}"#,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::OK);
    assert_eq!(replay["replayed"], true);
    assert_eq!(repo.0.lock().await.commits, 1);
}

#[tokio::test]
async fn http_contract_rejects_unknown_fields_before_any_commit() {
    let repo = MemoryRepository::new();
    let (router, _rx) = router(repo.clone());
    let (status, body) = post(
        router,
        "request-key-0002",
        r#"{"type":"sync_odd","unexpected":true}"#,
    )
    .await;
    assert_eq!(status, axum::http::StatusCode::UNPROCESSABLE_ENTITY);
    assert_eq!(body["error"], "请求 JSON 格式或字段无效");
    assert_eq!(repo.0.lock().await.commits, 0);
}
