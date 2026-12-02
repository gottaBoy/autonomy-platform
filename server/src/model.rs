use chrono::Utc;
use serde::{Deserialize, Serialize};
use uuid::Uuid;

pub type Position = [f64; 2];

pub fn id(prefix: &str) -> String {
    format!("{prefix}-{}", &Uuid::new_v4().simple().to_string()[..10])
}

pub fn now() -> String {
    Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Secs, true)
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Station {
    pub id: String,
    pub name: String,
    pub node: usize,
    pub position: Position,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Vehicle {
    pub id: String,
    pub name: String,
    pub plate: String,
    pub state: String,
    pub battery: u8,
    pub position: Position,
    pub node: usize,
    pub speed: f64,
    pub session_id: Option<String>,
    pub observed_at: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Order {
    pub id: String,
    pub vehicle_id: String,
    pub origin: String,
    pub destination: String,
    pub cargo: String,
    pub priority: String,
    pub state: String,
    pub created_at: String,
    pub session_id: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct RoutePlan {
    pub revision: u32,
    pub odd_version: u32,
    pub geometry: Vec<Position>,
    pub nodes: Vec<usize>,
    pub distance_m: u32,
    pub provider: String,
    pub session_reference: String,
    pub route_reference: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Session {
    pub id: String,
    pub order_id: String,
    pub vehicle_id: String,
    pub state: String,
    pub routes: Vec<RoutePlan>,
    pub active_revision: Option<u32>,
    pub pending_revision: Option<u32>,
    pub progress: f64,
    pub deviation_count: u32,
    pub created_at: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct DeliveryTask {
    pub id: String,
    pub session_id: String,
    pub revision: u32,
    pub state: String,
    pub ticks_remaining: u32,
    pub created_at: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct OddVersion {
    pub version: u32,
    pub speed_limit: u8,
    pub synced: bool,
    pub boundary: Vec<Position>,
    pub created_at: String,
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

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct MatchResult {
    pub id: String,
    pub name: String,
    pub geometry: Vec<Position>,
    pub point_count: usize,
    pub distance_m: u32,
    pub created_at: String,
    pub source: String,
    #[serde(default)]
    pub odd_version: Option<u32>,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Platform {
    pub revision: u64,
    pub mode: String,
    pub running: bool,
    pub hold_ack: bool,
    pub fail_routing: bool,
    pub vehicles: Vec<Vehicle>,
    pub orders: Vec<Order>,
    pub sessions: Vec<Session>,
    pub tasks: Vec<DeliveryTask>,
    pub odd_versions: Vec<OddVersion>,
    pub events: Vec<AuditEvent>,
    pub imports: Vec<MatchResult>,
    pub stations: Vec<Station>,
}

impl Platform {
    pub fn event(&mut self, kind: &str, level: &str, entity: &str, message: impl Into<String>) {
        self.events.insert(
            0,
            AuditEvent {
                id: id("evt"),
                at: now(),
                kind: kind.into(),
                level: level.into(),
                entity: entity.into(),
                message: message.into(),
                source: "simulator".into(),
            },
        );
        self.events.truncate(500);
    }
}

#[derive(Clone, Serialize, Deserialize, Debug)]
#[serde(tag = "type", rename_all = "snake_case", deny_unknown_fields)]
pub enum Command {
    CreateOrder {
        vehicle_id: String,
        destination: String,
        cargo: String,
        priority: String,
    },
    Dispatch {
        session_id: String,
    },
    RefreshRoute {
        session_id: String,
    },
    Deviation {
        session_id: String,
    },
    CompleteOrder {
        order_id: String,
    },
    CancelOrder {
        order_id: String,
    },
    SetSimulation {
        running: bool,
    },
    SetFaults {
        hold_ack: bool,
        fail_routing: bool,
    },
    SaveOdd {
        speed_limit: u8,
        // Preserve the payload hashes of commands recorded before these options existed.
        #[serde(skip_serializing_if = "Option::is_none")]
        boundary: Option<Vec<Position>>,
        #[serde(skip_serializing_if = "Option::is_none")]
        coordinate_system: Option<String>,
        #[serde(skip_serializing_if = "Option::is_none")]
        base_version: Option<u32>,
    },
    SyncOdd {
        #[serde(skip_serializing_if = "Option::is_none")]
        version: Option<u32>,
    },
    ImportRoute {
        name: String,
        coordinates: Vec<Position>,
        coordinate_system: String,
    },
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct CommandResult {
    pub revision: u64,
    pub message: String,
    pub entity_id: Option<String>,
    pub replayed: bool,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn legacy_command_payload_hash_inputs_are_unchanged() {
        for raw in [
            r#"{"type":"save_odd","speed_limit":15}"#,
            r#"{"type":"sync_odd"}"#,
        ] {
            let command: Command = serde_json::from_str(raw).unwrap();
            assert_eq!(serde_json::to_string(&command).unwrap(), raw);
        }
    }
}
