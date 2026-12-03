use super::shared::{DomainResult, Position};
use serde::{Deserialize, Serialize};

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
    state: String,
    pub battery: u8,
    pub position: Position,
    pub node: usize,
    pub speed: f64,
    session_id: Option<String>,
    pub observed_at: String,
}

impl Vehicle {
    pub fn simulated(
        id: String,
        name: String,
        plate: String,
        battery: u8,
        node: usize,
        position: Position,
    ) -> Self {
        Self {
            id,
            name,
            plate,
            battery,
            node,
            position,
            state: "idle".into(),
            session_id: None,
            speed: 0.0,
            observed_at: super::shared::now(),
        }
    }
    pub fn session_id(&self) -> Option<&str> {
        self.session_id.as_deref()
    }
    pub fn validate(&self) -> DomainResult<()> {
        if !["idle", "assigned", "driving"].contains(&self.state.as_str())
            || (self.state == "idle") != self.session_id.is_none()
            || !self.position.iter().all(|n| n.is_finite())
            || !self.speed.is_finite()
            || self.speed < 0.0
        {
            return Err("车辆状态或预约无效".into());
        }
        Ok(())
    }
    pub fn ensure_available(&self) -> DomainResult<()> {
        if self.session_id.is_some() {
            Err("该车辆已有活动会话，请选择空闲车辆".into())
        } else {
            Ok(())
        }
    }
    pub fn reserve(&mut self, session_id: &str) -> DomainResult<()> {
        self.ensure_available()?;
        self.session_id = Some(session_id.into());
        self.state = "assigned".into();
        Ok(())
    }
    pub fn start(&mut self, session_id: &str) -> DomainResult<()> {
        if self.session_id() != Some(session_id) {
            return Err("车辆预约与导航会话不一致".into());
        }
        self.state = "driving".into();
        Ok(())
    }
    pub fn release(&mut self, session_id: &str) -> DomainResult<()> {
        if self.session_id() != Some(session_id) {
            return Err("车辆预约与导航会话不一致".into());
        }
        self.session_id = None;
        self.state = "idle".into();
        self.speed = 0.0;
        Ok(())
    }
    pub fn pause(&mut self) {
        self.speed = 0.0;
    }
    pub fn observe(&mut self, position: Position, speed: f64) {
        self.position = position;
        self.speed = speed;
        self.observed_at = super::shared::now();
    }
}
