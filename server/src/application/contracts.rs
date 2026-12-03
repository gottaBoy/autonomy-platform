use crate::domain::shared::Position;
use serde::{Deserialize, Serialize};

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
