use super::shared::{DomainResult, Position};
use serde::{Deserialize, Serialize};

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
    state: String,
    routes: Vec<RoutePlan>,
    active_revision: Option<u32>,
    pending_revision: Option<u32>,
    progress: f64,
    deviation_count: u32,
    pub created_at: String,
}

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct DeliveryTask {
    pub id: String,
    pub session_id: String,
    pub revision: u32,
    state: String,
    pub ticks_remaining: u32,
    pub created_at: String,
}

impl Session {
    pub fn planned(
        id: String,
        order_id: String,
        vehicle_id: String,
        route: RoutePlan,
    ) -> DomainResult<Self> {
        route.validate()?;
        if route.revision != 1 {
            return Err("首条路线版本必须为 1".into());
        }
        Ok(Self {
            id,
            order_id,
            vehicle_id,
            state: "planned".into(),
            routes: vec![route],
            active_revision: None,
            pending_revision: None,
            progress: 0.0,
            deviation_count: 0,
            created_at: super::shared::now(),
        })
    }
    pub fn state(&self) -> &str {
        &self.state
    }
    pub fn routes(&self) -> &[RoutePlan] {
        &self.routes
    }
    pub fn latest(&self) -> &RoutePlan {
        self.routes.last().expect("validated session has a route")
    }
    pub fn active_revision(&self) -> Option<u32> {
        self.active_revision
    }
    pub fn pending_revision(&self) -> Option<u32> {
        self.pending_revision
    }
    pub fn active_route(&self) -> Option<&RoutePlan> {
        self.routes
            .iter()
            .find(|r| Some(r.revision) == self.active_revision)
    }
    pub fn route(&self, revision: u32) -> Option<&RoutePlan> {
        self.routes.iter().find(|r| r.revision == revision)
    }
    pub fn validate(&self) -> DomainResult<()> {
        if self.routes.is_empty()
            || self.routes[0].revision != 1
            || self
                .routes
                .windows(2)
                .any(|r| r[1].revision != r[0].revision + 1)
            || !self.progress.is_finite()
            || !(0.0..=1.0).contains(&self.progress)
            || self.deviation_count > 3
        {
            return Err("导航会话路线或进度无效".into());
        }
        for route in &self.routes {
            route.validate()?;
        }
        let valid = match self.state() {
            "planned" | "cancelled" => {
                self.active_revision.is_none() && self.pending_revision.is_none()
            }
            "waiting_ack" => self.active_revision.is_none() && self.pending_revision.is_some(),
            "active" | "arrived" => {
                self.active_revision.is_some() && self.pending_revision.is_none()
            }
            "replanning" => self.active_revision.is_some() && self.pending_revision.is_some(),
            _ => false,
        };
        if !valid
            || self
                .active_revision
                .is_some_and(|r| self.route(r).is_none())
            || self
                .pending_revision
                .is_some_and(|r| r != self.latest().revision)
            || self
                .pending_revision
                .is_some_and(|r| self.active_revision.is_some_and(|a| r <= a))
        {
            return Err("导航会话确认版本与状态不一致".into());
        }
        Ok(())
    }
    pub fn ensure_dispatchable(&self) -> DomainResult<()> {
        if self.state != "planned" {
            return Err("仅待下发的会话可以投递".into());
        }
        Ok(())
    }
    pub fn ensure_refreshable(&self) -> DomainResult<()> {
        if self.active_revision.is_some() || !["planned", "waiting_ack"].contains(&self.state()) {
            return Err("仅未执行的会话可以重新规划；执行中请使用偏航重算".into());
        }
        Ok(())
    }
    pub fn ensure_deviation(&self) -> DomainResult<()> {
        if self.state != "active" {
            return Err("只有执行中的会话可以触发偏航".into());
        }
        if self.deviation_count >= 3 {
            return Err("本会话已达到 3 次重算上限".into());
        }
        Ok(())
    }
    pub fn replace_plan(&mut self, route: RoutePlan) -> DomainResult<()> {
        self.ensure_refreshable()?;
        self.ensure_next(&route)?;
        self.routes.push(route);
        self.pending_revision = None;
        self.state = "planned".into();
        Ok(())
    }
    fn ensure_next(&self, route: &RoutePlan) -> DomainResult<()> {
        route.validate()?;
        if route.revision != self.latest().revision + 1 {
            return Err("路线版本必须连续递增".into());
        }
        Ok(())
    }
    pub fn deviate(&mut self, route: RoutePlan) -> DomainResult<()> {
        self.ensure_deviation()?;
        self.ensure_next(&route)?;
        self.routes.push(route);
        self.deviation_count += 1;
        Ok(())
    }
    pub fn queue_latest(&mut self) -> DomainResult<DeliveryTask> {
        let revision = self.latest().revision;
        if self.pending_revision.is_some()
            || !["planned", "active"].contains(&self.state())
            || self
                .active_revision
                .is_some_and(|active| revision <= active)
        {
            return Err("路线已在投递或当前会话不可下发".into());
        }
        self.pending_revision = Some(revision);
        self.state = if self.active_revision.is_some() {
            "replanning"
        } else {
            "waiting_ack"
        }
        .into();
        Ok(DeliveryTask {
            id: super::shared::id("task"),
            session_id: self.id.clone(),
            revision,
            state: "pending".into(),
            ticks_remaining: 2,
            created_at: super::shared::now(),
        })
    }
    pub fn awaits(&self, revision: u32) -> bool {
        self.pending_revision == Some(revision)
            && self.state != "cancelled"
            && self.route(revision).is_some()
    }
    pub fn acknowledge(&mut self, revision: u32) -> DomainResult<super::events::DomainEvent> {
        if !self.awaits(revision) {
            return Err("ACK 不匹配当前待确认路线".into());
        }
        self.active_revision = Some(revision);
        self.pending_revision = None;
        self.state = "active".into();
        self.progress = 0.0;
        Ok(super::events::DomainEvent::RouteAcknowledged {
            session_id: self.id.clone(),
            revision,
        })
    }
    pub fn block_pending(&mut self) {
        self.pending_revision = None;
        self.state = if self.active_revision.is_some() {
            "active"
        } else {
            "planned"
        }
        .into();
    }
    pub fn cancel(&mut self) -> DomainResult<()> {
        if self.active_revision.is_some() || !["planned", "waiting_ack"].contains(&self.state()) {
            return Err("执行中订单不支持直接取消；本项目不发送车辆停车指令".into());
        }
        self.state = "cancelled".into();
        self.pending_revision = None;
        Ok(())
    }
    pub fn advance(&mut self, speed: u8) -> DomainResult<(Position, bool)> {
        if self.state != "active" {
            return Err("只有执行中的会话可以更新路程".into());
        }
        let route = self.active_route().ok_or("活动路线不存在")?;
        let progress = (self.progress
            + (speed as f64 / 3.6 * 8.0) / (route.distance_m.max(1) as f64))
            .min(1.0);
        let position = super::geometry::interpolate(&route.geometry, progress);
        self.progress = progress;
        if progress >= 1.0 {
            self.state = "arrived".into();
        }
        Ok((position, progress >= 1.0))
    }
}

impl DeliveryTask {
    pub fn state(&self) -> &str {
        &self.state
    }
    pub fn validate(&self) -> DomainResult<()> {
        if ![
            "pending",
            "acked",
            "blocked",
            "stale",
            "cancelled",
            "superseded",
        ]
        .contains(&self.state())
            || self.revision == 0
        {
            return Err("投递任务状态无效".into());
        }
        Ok(())
    }
    pub fn elapse(&mut self) -> bool {
        if self.state != "pending" {
            return false;
        }
        self.ticks_remaining = self.ticks_remaining.saturating_sub(1);
        self.ticks_remaining == 0
    }
    pub fn supersede(&mut self) {
        if self.state == "pending" {
            self.state = "superseded".into();
        }
    }
    pub fn cancel(&mut self) {
        if self.state == "pending" {
            self.state = "cancelled".into();
        }
    }
    pub fn finish(&mut self, status: &str) -> DomainResult<()> {
        if self.state != "pending" || !["acked", "blocked", "stale"].contains(&status) {
            return Err("投递任务终态转换无效".into());
        }
        self.state = status.into();
        Ok(())
    }
}

impl RoutePlan {
    pub fn validate(&self) -> DomainResult<()> {
        if self.revision == 0
            || self.odd_version == 0
            || self.geometry.len() < 2
            || self.nodes.len() < 2
            || self.distance_m == 0
            || !self.geometry.iter().flatten().all(|n| n.is_finite())
        {
            return Err("路线制品或版本无效".into());
        }
        Ok(())
    }
}
