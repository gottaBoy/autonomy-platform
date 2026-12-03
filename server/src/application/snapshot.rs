use crate::domain::events::{DomainEvent, EventKind, EventLevel};
pub use crate::domain::{
    events::AuditEvent,
    fleet::{Station, Vehicle},
    mapping::MatchResult,
    navigation::{DeliveryTask, Session},
    odd::OddVersion,
    orders::Order,
};
use serde::{Deserialize, Serialize};
use std::collections::HashSet;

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
    pub fn event(
        &mut self,
        kind: EventKind,
        level: EventLevel,
        entity: &str,
        message: impl Into<String>,
    ) {
        self.record(DomainEvent::new(kind, level, entity, message));
    }
    pub fn record(&mut self, event: DomainEvent) {
        self.events.insert(0, event.into_audit());
        self.events.truncate(500);
    }

    /// The persisted workspace is a consistency envelope, not a domain aggregate.
    pub fn validate(&self) -> Result<(), String> {
        let fail = || "持久化快照跨聚合约束无效，未执行命令或覆盖数据".to_string();
        if self.mode != "simulation" || self.odd_versions.is_empty() {
            return Err(fail());
        }
        if self
            .odd_versions
            .windows(2)
            .any(|v| v[0].version >= v[1].version)
        {
            return Err(fail());
        }
        for odd in &self.odd_versions {
            odd.validate().map_err(|_| fail())?;
        }
        let mut ids = HashSet::new();
        for v in &self.vehicles {
            v.validate().map_err(|_| fail())?;
            if !ids.insert(&v.id) || v.node >= crate::domain::geometry::NODES.len() {
                return Err(fail());
            }
            if let Some(id) = v.session_id() {
                let Some(s) = self.sessions.iter().find(|s| s.id == id) else {
                    return Err(fail());
                };
                if s.vehicle_id != v.id || ["arrived", "cancelled"].contains(&s.state()) {
                    return Err(fail());
                }
            }
        }
        ids.clear();
        for order in &self.orders {
            order.validate().map_err(|_| fail())?;
            if !ids.insert(&order.id) {
                return Err(fail());
            }
            let Some(s) = self.sessions.iter().find(|s| s.id == order.session_id) else {
                return Err(fail());
            };
            if s.order_id != order.id || s.vehicle_id != order.vehicle_id {
                return Err(fail());
            }
            let compatible = match s.state() {
                "planned" | "waiting_ack" => order.state() == "planned",
                "active" | "replanning" => order.state() == "executing",
                "arrived" => ["arrived", "completed"].contains(&order.state()),
                "cancelled" => order.state() == "cancelled",
                _ => false,
            };
            if !compatible {
                return Err(fail());
            }
        }
        ids.clear();
        for s in &self.sessions {
            s.validate().map_err(|_| fail())?;
            if !ids.insert(&s.id) || s.routes().is_empty() {
                return Err(fail());
            }
            let Some(vehicle) = self.vehicles.iter().find(|v| v.id == s.vehicle_id) else {
                return Err(fail());
            };
            if !self
                .orders
                .iter()
                .any(|o| o.id == s.order_id && o.session_id == s.id)
            {
                return Err(fail());
            }
            if !["arrived", "cancelled"].contains(&s.state()) && vehicle.session_id() != Some(&s.id)
            {
                return Err(fail());
            }
            if s.active_revision().is_some() && s.active_route().is_none() {
                return Err(fail());
            }
            if s.state() == "active" && s.active_revision().is_none() {
                return Err(fail());
            }
            if s.routes()
                .windows(2)
                .any(|r| r[1].revision != r[0].revision + 1)
            {
                return Err(fail());
            }
            for route in s.routes() {
                if route.geometry.len() < 2
                    || route.nodes.len() < 2
                    || route
                        .nodes
                        .iter()
                        .any(|n| *n >= crate::domain::geometry::NODES.len())
                    || !self
                        .odd_versions
                        .iter()
                        .any(|odd| odd.version == route.odd_version)
                {
                    return Err(fail());
                }
            }
            let pending: Vec<_> = self
                .tasks
                .iter()
                .filter(|t| t.session_id == s.id && t.state() == "pending")
                .collect();
            match s.pending_revision() {
                Some(revision)
                    if pending.len() != 1
                        || pending[0].revision != revision
                        || s.route(revision).is_none() =>
                {
                    return Err(fail());
                }
                None if !pending.is_empty() => return Err(fail()),
                _ => {}
            }
        }
        ids.clear();
        for t in &self.tasks {
            t.validate().map_err(|_| fail())?;
            if !ids.insert(&t.id)
                || !self
                    .sessions
                    .iter()
                    .any(|s| s.id == t.session_id && s.route(t.revision).is_some())
            {
                return Err(fail());
            }
        }
        Ok(())
    }
}
