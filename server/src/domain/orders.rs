use super::shared::DomainResult;
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct Order {
    pub id: String,
    pub vehicle_id: String,
    pub origin: String,
    pub destination: String,
    pub cargo: String,
    pub priority: String,
    state: String,
    pub created_at: String,
    pub session_id: String,
}

impl Order {
    pub fn plan(
        vehicle_id: String,
        origin: String,
        destination: String,
        cargo: &str,
        priority: String,
        session_id: String,
    ) -> DomainResult<Self> {
        let cargo = cargo.trim();
        if cargo.is_empty() || cargo.chars().count() > 100 {
            return Err("货物说明须为 1–100 个字符".into());
        }
        if priority != "normal" && priority != "urgent" {
            return Err("订单优先级无效".into());
        }
        Ok(Self {
            id: super::shared::id("ord"),
            vehicle_id,
            origin,
            destination,
            cargo: cargo.into(),
            priority,
            state: "planned".into(),
            created_at: super::shared::now(),
            session_id,
        })
    }

    pub fn state(&self) -> &str {
        &self.state
    }
    pub fn validate(&self) -> DomainResult<()> {
        if !["planned", "executing", "arrived", "completed", "cancelled"].contains(&self.state())
            || !["normal", "urgent"].contains(&self.priority.as_str())
            || self.cargo.trim().is_empty()
            || self.cargo.chars().count() > 100
        {
            return Err("订单状态或货物无效".into());
        }
        Ok(())
    }

    pub fn start(&mut self) -> DomainResult<()> {
        if !["planned", "executing"].contains(&self.state.as_str()) {
            return Err("当前订单状态不能开始运输".into());
        }
        self.state = "executing".into();
        Ok(())
    }

    pub fn arrive(&mut self) -> DomainResult<()> {
        if self.state != "executing" {
            return Err("只有运输中的订单可以到达".into());
        }
        self.state = "arrived".into();
        Ok(())
    }

    pub fn complete(&mut self) -> DomainResult<super::events::DomainEvent> {
        if self.state != "arrived" {
            return Err("只有车辆已到达的订单可以确认履约".into());
        }
        self.state = "completed".into();
        Ok(super::events::DomainEvent::OrderFulfilled {
            order_id: self.id.clone(),
        })
    }

    pub fn cancel(&mut self, navigation_active: bool) -> DomainResult<super::events::DomainEvent> {
        if !["planned", "executing"].contains(&self.state.as_str()) {
            return Err("该订单当前不可取消".into());
        }
        if navigation_active {
            return Err("执行中订单不支持直接取消；本项目不发送车辆停车指令".into());
        }
        self.state = "cancelled".into();
        Ok(super::events::DomainEvent::OrderCancelled {
            order_id: self.id.clone(),
        })
    }
}
