use super::{
    geometry,
    odd::OddVersion,
    shared::{DomainResult, Position, id, now},
};
use serde::{Deserialize, Serialize};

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

impl MatchResult {
    pub fn validate_import(
        name: &str,
        coordinates: Vec<Position>,
        crs: &str,
        odd: &OddVersion,
    ) -> DomainResult<Self> {
        if crs != "WGS84" {
            return Err("首版仅接受显式 WGS84 坐标，未进行坐标转换".into());
        }
        if name.trim().is_empty()
            || name.chars().count() > 80
            || coordinates.len() < 2
            || coordinates.len() > 2000
        {
            return Err("路线名称或点数无效（2–2000 点）".into());
        }
        if !geometry::route_inside(&coordinates, &odd.boundary) {
            return Err("路线存在非法坐标或整段超出 ODD 边界".into());
        }
        if coordinates
            .windows(2)
            .any(|p| geometry::distance(p[0], p[1]) > 1500.0)
        {
            return Err("相邻路线点间距超过模拟场景限制".into());
        }
        let distance_m = geometry::length(&coordinates);
        if distance_m < 1 {
            return Err("路线长度必须大于 0".into());
        }
        Ok(Self {
            id: id("import"),
            name: name.trim().into(),
            point_count: coordinates.len(),
            distance_m,
            geometry: coordinates,
            created_at: now(),
            source: "geometry-validation-only".into(),
            odd_version: Some(odd.version),
        })
    }
}
