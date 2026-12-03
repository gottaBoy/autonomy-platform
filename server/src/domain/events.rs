use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum EventKind {
    System,
    Order,
    Dispatch,
    Replan,
    Deviation,
    Fulfillment,
    Simulation,
    Odd,
    Import,
    Ack,
    Arrival,
}

#[derive(Clone, Copy, Serialize, Deserialize, Debug)]
#[serde(rename_all = "snake_case")]
pub enum EventLevel {
    Info,
    Warning,
    Error,
}

pub enum DomainEvent {
    OrderFulfilled {
        order_id: String,
    },
    OrderCancelled {
        order_id: String,
    },
    RouteAcknowledged {
        session_id: String,
        revision: u32,
    },
    NavigationArrived {
        session_id: String,
    },
    OddConfirmed {
        version: u32,
    },
    Notice {
        kind: EventKind,
        level: EventLevel,
        aggregate_id: String,
        message: String,
    },
}

impl DomainEvent {
    pub fn new(
        kind: EventKind,
        level: EventLevel,
        aggregate_id: &str,
        message: impl Into<String>,
    ) -> Self {
        Self::Notice {
            kind,
            level,
            aggregate_id: aggregate_id.into(),
            message: message.into(),
        }
    }
    pub fn into_audit(self) -> AuditEvent {
        fn label<T: Serialize>(value: T) -> String {
            serde_json::to_value(value)
                .unwrap()
                .as_str()
                .unwrap()
                .into()
        }
        let (kind, level, entity, message) = match self {
            Self::OrderFulfilled { order_id } => (
                EventKind::Fulfillment,
                EventLevel::Info,
                order_id,
                "调度员已确认订单履约完成".into(),
            ),
            Self::OrderCancelled { order_id } => (
                EventKind::Order,
                EventLevel::Warning,
                order_id,
                "未执行订单已取消，待投递任务已撤销".into(),
            ),
            Self::RouteAcknowledged {
                session_id,
                revision,
            } => (
                EventKind::Ack,
                EventLevel::Info,
                session_id,
                format!("模拟车端 ACK 已确认，路线 v{revision} 开始执行"),
            ),
            Self::NavigationArrived { session_id } => (
                EventKind::Arrival,
                EventLevel::Info,
                session_id,
                "车辆已到达目的地；订单等待调度员确认履约".into(),
            ),
            Self::OddConfirmed { version } => (
                EventKind::Odd,
                EventLevel::Info,
                "odd".into(),
                format!("ODD v{version} 已获本地模拟供应商确认（非百度确认）"),
            ),
            Self::Notice {
                kind,
                level,
                aggregate_id,
                message,
            } => (kind, level, aggregate_id, message),
        };
        AuditEvent {
            id: super::shared::id("evt"),
            at: super::shared::now(),
            kind: label(kind),
            level: label(level),
            entity,
            message,
            source: "simulator".into(),
        }
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct AuditEvent {
    pub id: String,
    pub at: String,
    pub kind: String,
    pub level: String,
    pub entity: String,
    pub message: String,
    pub source: String,
}
