use super::{
    geometry,
    shared::{DomainResult, Position, now},
};
use serde::{Deserialize, Serialize};

#[derive(Clone, Serialize, Deserialize, Debug)]
pub struct OddVersion {
    pub version: u32,
    pub speed_limit: u8,
    synced: bool,
    pub boundary: Vec<Position>,
    pub created_at: String,
}

#[derive(Clone)]
pub struct OddBoundary(Vec<Position>);
impl OddBoundary {
    pub fn wgs84(points: Vec<Position>) -> DomainResult<Self> {
        geometry::validate_boundary(&points)?;
        Ok(Self(points))
    }
}

pub struct SpeedLimit(u8);
impl SpeedLimit {
    pub fn new(kmh: u8) -> DomainResult<Self> {
        if !(5..=25).contains(&kmh) {
            return Err("模拟限速须为 5–25 km/h".into());
        }
        Ok(Self(kmh))
    }
}

impl OddVersion {
    pub fn initial(speed: u8, boundary: Vec<Position>) -> DomainResult<Self> {
        let mut version = Self::new(1, SpeedLimit::new(speed)?, OddBoundary::wgs84(boundary)?);
        version.synced = true;
        Ok(version)
    }
    fn new(version: u32, speed: SpeedLimit, boundary: OddBoundary) -> Self {
        Self {
            version,
            speed_limit: speed.0,
            synced: false,
            boundary: boundary.0,
            created_at: now(),
        }
    }
    pub fn revise(
        &self,
        speed: u8,
        boundary: Option<Vec<Position>>,
        crs: Option<&str>,
        base: Option<u32>,
    ) -> DomainResult<Self> {
        let speed = SpeedLimit::new(speed)?;
        if base.is_some_and(|v| v != self.version) {
            return Err("ODD 已被更新，请加载最新版本后重新编辑".into());
        }
        if crs.is_some_and(|c| c != "WGS84") || (boundary.is_some() && crs != Some("WGS84")) {
            return Err("围栏需显式声明 WGS84；未进行坐标转换".into());
        }
        Ok(Self::new(
            self.version + 1,
            speed,
            OddBoundary::wgs84(boundary.unwrap_or_else(|| self.boundary.clone()))?,
        ))
    }
    pub fn synced(&self) -> bool {
        self.synced
    }
    pub fn validate(&self) -> DomainResult<()> {
        if self.version == 0 {
            return Err("ODD 版本无效".into());
        }
        SpeedLimit::new(self.speed_limit)?;
        OddBoundary::wgs84(self.boundary.clone())?;
        Ok(())
    }
    pub fn confirm(&mut self, version: Option<u32>) -> DomainResult<super::events::DomainEvent> {
        if version.is_some_and(|v| v != self.version) {
            return Err("待同步 ODD 不是最新版本，请刷新后重试".into());
        }
        if self.synced {
            return Err("当前版本已同步".into());
        }
        self.synced = true;
        Ok(super::events::DomainEvent::OddConfirmed {
            version: self.version,
        })
    }
    pub fn ensure_planning(&self, message: &str) -> DomainResult<()> {
        if !self.synced {
            return Err(message.into());
        }
        Ok(())
    }
    pub fn permits(&self, version: u32, geometry: &[Position]) -> bool {
        self.synced && self.version == version && geometry::route_inside(geometry, &self.boundary)
    }
}
