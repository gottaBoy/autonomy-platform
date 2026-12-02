use crate::{model::*, routing};

pub fn seed() -> Platform {
    let stations = [
        (0, "西南集散点"),
        (3, "南侧装卸区"),
        (4, "西门等待区"),
        (7, "东侧配送站"),
        (8, "北侧仓库"),
        (11, "东北充电站"),
    ]
    .iter()
    .map(|(node, name)| Station {
        id: format!("station-{node}"),
        name: (*name).into(),
        node: *node,
        position: routing::NODES[*node],
    })
    .collect();
    let mut state = Platform {
        revision: 1,
        mode: "simulation".into(),
        running: false,
        hold_ack: false,
        fail_routing: false,
        vehicles: [
            (0, "01", "005", 78),
            (4, "02", "006", 92),
            (8, "03", "007", 64),
            (11, "04", "008", 86),
        ]
        .iter()
        .map(|(node, n, plate, battery)| Vehicle {
            id: format!("AV-{n}"),
            name: format!("无人运输车 {n}"),
            plate: format!("SIM-{plate}"),
            state: "idle".into(),
            battery: *battery,
            position: routing::NODES[*node],
            node: *node,
            speed: 0.0,
            session_id: None,
            observed_at: now(),
        })
        .collect(),
        orders: vec![],
        sessions: vec![],
        tasks: vec![],
        events: vec![],
        imports: vec![],
        stations,
        odd_versions: vec![OddVersion {
            version: 1,
            speed_limit: 15,
            synced: true,
            boundary: routing::boundary(),
            created_at: now(),
        }],
    };
    state.event(
        "system",
        "info",
        "platform",
        "本地模拟环境已初始化 · 未连接实车或外部地图服务",
    );
    let first = apply(
        &mut state,
        Command::CreateOrder {
            vehicle_id: "AV-01".into(),
            destination: "station-7".into(),
            cargo: "园区物料 · 240 kg".into(),
            priority: "normal".into(),
        },
    )
    .unwrap()
    .1
    .unwrap();
    apply(&mut state, Command::Dispatch { session_id: first }).unwrap();
    state.running = true;
    tick(&mut state);
    tick(&mut state);
    state.running = false;
    let second = apply(
        &mut state,
        Command::CreateOrder {
            vehicle_id: "AV-02".into(),
            destination: "station-11".into(),
            cargo: "备件配送 · 80 kg".into(),
            priority: "urgent".into(),
        },
    )
    .unwrap()
    .1
    .unwrap();
    apply(&mut state, Command::Dispatch { session_id: second }).unwrap();
    state
}

fn session_index(state: &Platform, id: &str) -> Result<usize, String> {
    state
        .sessions
        .iter()
        .position(|s| s.id == id)
        .ok_or("导航会话不存在".into())
}

fn enqueue(state: &mut Platform, index: usize, revision: u32) {
    let session = &mut state.sessions[index];
    session.pending_revision = Some(revision);
    session.state = if session.active_revision.is_some() {
        "replanning"
    } else {
        "waiting_ack"
    }
    .into();
    let session_id = session.id.clone();
    state.tasks.push(DeliveryTask {
        id: id("task"),
        session_id: session_id.clone(),
        revision,
        state: "pending".into(),
        ticks_remaining: 2,
        created_at: now(),
    });
    state.event(
        "dispatch",
        "info",
        &session_id,
        format!("路线 v{revision} 已进入投递队列，等待模拟车端 ACK"),
    );
}

pub fn apply(state: &mut Platform, command: Command) -> Result<(String, Option<String>), String> {
    match command {
        Command::CreateOrder {
            vehicle_id,
            destination,
            cargo,
            priority,
        } => {
            let cargo = cargo.trim();
            if cargo.is_empty() || cargo.chars().count() > 100 {
                return Err("货物说明须为 1–100 个字符".into());
            }
            if priority != "normal" && priority != "urgent" {
                return Err("订单优先级无效".into());
            }
            let v = state
                .vehicles
                .iter()
                .find(|v| v.id == vehicle_id)
                .ok_or("车辆不存在")?;
            if v.session_id.is_some() {
                return Err("该车辆已有活动会话，请选择空闲车辆".into());
            }
            let target = state
                .stations
                .iter()
                .find(|s| s.id == destination)
                .ok_or("目的站点不存在")?;
            let odd = state.odd_versions.last().unwrap();
            if !odd.synced {
                return Err("当前 ODD 版本尚未同步，不能规划路线".into());
            }
            if state.fail_routing {
                return Err("模拟算路服务不可用；未创建订单或路线".into());
            }
            let route = routing::plan(v.node, target.node, 1, odd.version, None, &odd.boundary)?;
            let origin = state
                .stations
                .iter()
                .find(|s| s.node == v.node)
                .map(|s| s.name.clone())
                .unwrap_or_else(|| "车辆当前位置".into());
            let (order_id, session_id) = (id("ord"), id("nav"));
            let index = state
                .vehicles
                .iter()
                .position(|v| v.id == vehicle_id)
                .unwrap();
            state.vehicles[index].session_id = Some(session_id.clone());
            state.vehicles[index].state = "assigned".into();
            state.orders.insert(
                0,
                Order {
                    id: order_id.clone(),
                    vehicle_id: vehicle_id.clone(),
                    origin,
                    destination: target.name.clone(),
                    cargo: cargo.into(),
                    priority,
                    state: "planned".into(),
                    created_at: now(),
                    session_id: session_id.clone(),
                },
            );
            state.sessions.insert(
                0,
                Session {
                    id: session_id.clone(),
                    order_id: order_id.clone(),
                    vehicle_id,
                    state: "planned".into(),
                    routes: vec![route],
                    active_revision: None,
                    pending_revision: None,
                    progress: 0.0,
                    deviation_count: 0,
                    created_at: now(),
                },
            );
            state.event(
                "order",
                "info",
                &order_id,
                "订单已创建，ODD 检查通过，模拟路线 v1 已生成",
            );
            Ok(("订单与路线已创建".into(), Some(session_id)))
        }
        Command::Dispatch { session_id } => {
            let i = session_index(state, &session_id)?;
            if state.sessions[i].state != "planned" {
                return Err("仅待下发的会话可以投递".into());
            }
            let odd = state.odd_versions.last().unwrap();
            let route = state.sessions[i].routes.last().unwrap();
            if !odd.synced || route.odd_version != odd.version {
                return Err("ODD 已更新或未同步，请同步后在原会话重新规划".into());
            }
            if !routing::route_inside(&route.geometry, &odd.boundary) {
                return Err("路线越界，不能下发".into());
            }
            enqueue(state, i, route.revision);
            Ok(("路线已下发，等待模拟车端确认".into(), Some(session_id)))
        }
        Command::RefreshRoute { session_id } => {
            let i = session_index(state, &session_id)?;
            let session = &state.sessions[i];
            if session.active_revision.is_some()
                || !["planned", "waiting_ack"].contains(&session.state.as_str())
            {
                return Err("仅未执行的会话可以重新规划；执行中请使用偏航重算".into());
            }
            let odd = state.odd_versions.last().unwrap();
            if !odd.synced {
                return Err("当前 ODD 尚未同步，不能重新规划".into());
            }
            if state.fail_routing {
                return Err("模拟算路服务不可用；原路线和投递任务保持不变".into());
            }
            let vehicle = state
                .vehicles
                .iter()
                .find(|v| v.id == session.vehicle_id)
                .unwrap();
            let previous = session.routes.last().unwrap();
            let revision = previous.revision + 1;
            let route = routing::plan(
                vehicle.node,
                *previous.nodes.last().unwrap(),
                revision,
                odd.version,
                None,
                &odd.boundary,
            )?;
            for task in state
                .tasks
                .iter_mut()
                .filter(|t| t.session_id == session_id && t.state == "pending")
            {
                task.state = "superseded".into();
            }
            let session = &mut state.sessions[i];
            session.routes.push(route);
            session.pending_revision = None;
            session.state = "planned".into();
            state.event(
                "replan",
                "info",
                &session_id,
                format!(
                    "原会话路线 v{revision} 已按 ODD v{} 重新规划；旧投递任务已撤销，等待重新下发",
                    odd.version,
                ),
            );
            Ok((
                format!("路线 v{revision} 已生成，等待下发"),
                Some(session_id),
            ))
        }
        Command::Deviation { session_id } => {
            let i = session_index(state, &session_id)?;
            let session = &state.sessions[i];
            if session.state != "active" {
                return Err("只有执行中的会话可以触发偏航".into());
            }
            if session.deviation_count >= 3 {
                return Err("本会话已达到 3 次重算上限".into());
            }
            let odd = state.odd_versions.last().unwrap();
            if !odd.synced {
                return Err("ODD 尚未同步，阻断重算投递".into());
            }
            if state.fail_routing {
                state.event(
                    "replan",
                    "error",
                    &session_id,
                    "偏航重算失败：模拟算路服务不可用；保留当前路线，未投递新路线",
                );
                return Ok((
                    "已记录重算失败，当前路线版本未切换".into(),
                    Some(session_id),
                ));
            }
            let active = session
                .routes
                .iter()
                .find(|r| Some(r.revision) == session.active_revision)
                .unwrap();
            let vehicle = state
                .vehicles
                .iter()
                .find(|v| v.id == session.vehicle_id)
                .unwrap();
            let end = *active.nodes.last().unwrap();
            let mut start = routing::nearest(vehicle.position);
            if start == end {
                start = active.nodes[active.nodes.len() - 2];
            }
            let blocked = active
                .nodes
                .windows(2)
                .find(|p| p[0] == start || p[1] == start)
                .map(|p| (p[0], p[1]));
            let revision = session.routes.last().unwrap().revision + 1;
            let mut route =
                routing::plan(start, end, revision, odd.version, blocked, &odd.boundary)?;
            if route.geometry.first() != Some(&vehicle.position) {
                route.geometry.insert(0, vehicle.position);
                if !routing::route_inside(&route.geometry, &odd.boundary) {
                    return Err("车辆当前位置无法在 ODD 内连接新路线；保留当前版本".into());
                }
                route.distance_m = routing::length(&route.geometry);
            }
            state.sessions[i].routes.push(route);
            state.sessions[i].deviation_count += 1;
            if let Some(vehicle) = state
                .vehicles
                .iter_mut()
                .find(|v| v.session_id.as_deref() == Some(&session_id))
            {
                vehicle.speed = 0.0;
            }
            state.event(
                "deviation",
                "warning",
                &session_id,
                "模拟车端报告偏航，已规避一段原路线；新版本确认前保持原版本",
            );
            enqueue(state, i, revision);
            Ok((
                format!("偏航已记录，路线 v{revision} 等待确认"),
                Some(session_id),
            ))
        }
        Command::CompleteOrder { order_id } => {
            let i = state
                .orders
                .iter()
                .position(|o| o.id == order_id)
                .ok_or("订单不存在")?;
            if state.orders[i].state != "arrived" {
                return Err("只有车辆已到达的订单可以确认履约".into());
            }
            state.orders[i].state = "completed".into();
            state.event("fulfillment", "info", &order_id, "调度员已确认订单履约完成");
            Ok(("已确认履约完成".into(), Some(order_id)))
        }
        Command::CancelOrder { order_id } => {
            let i = state
                .orders
                .iter()
                .position(|o| o.id == order_id)
                .ok_or("订单不存在")?;
            if !["planned", "executing"].contains(&state.orders[i].state.as_str()) {
                return Err("该订单当前不可取消".into());
            }
            let session_id = state.orders[i].session_id.clone();
            let si = session_index(state, &session_id)?;
            if state.sessions[si].active_revision.is_some() {
                return Err("执行中订单不支持直接取消；本项目不发送车辆停车指令".into());
            }
            state.orders[i].state = "cancelled".into();
            state.sessions[si].state = "cancelled".into();
            state.sessions[si].pending_revision = None;
            for task in state
                .tasks
                .iter_mut()
                .filter(|t| t.session_id == session_id && t.state == "pending")
            {
                task.state = "cancelled".into();
            }
            if let Some(v) = state
                .vehicles
                .iter_mut()
                .find(|v| v.session_id.as_deref() == Some(&session_id))
            {
                v.session_id = None;
                v.state = "idle".into();
                v.speed = 0.0;
            }
            state.event(
                "order",
                "warning",
                &order_id,
                "未执行订单已取消，待投递任务已撤销",
            );
            Ok(("订单已取消".into(), Some(order_id)))
        }
        Command::SetSimulation { running } => {
            state.running = running;
            if !running {
                for v in &mut state.vehicles {
                    v.speed = 0.0;
                }
            }
            state.event(
                "simulation",
                "info",
                "platform",
                if running {
                    "演练时钟已启动"
                } else {
                    "演练时钟已暂停"
                },
            );
            Ok((
                if running {
                    "演练已启动"
                } else {
                    "演练已暂停"
                }
                .into(),
                None,
            ))
        }
        Command::SetFaults {
            hold_ack,
            fail_routing,
        } => {
            state.hold_ack = hold_ack;
            state.fail_routing = fail_routing;
            state.event(
                "simulation",
                "warning",
                "platform",
                format!("故障设置更新：暂停 ACK={hold_ack}，算路故障={fail_routing}"),
            );
            Ok(("模拟故障设置已更新".into(), None))
        }
        Command::SaveOdd {
            speed_limit,
            boundary,
            coordinate_system,
            base_version,
        } => {
            if !(5..=25).contains(&speed_limit) {
                return Err("模拟限速须为 5–25 km/h".into());
            }
            let current = state.odd_versions.last().unwrap();
            if base_version.is_some_and(|v| v != current.version) {
                return Err("ODD 已被更新，请加载最新版本后重新编辑".into());
            }
            if coordinate_system
                .as_deref()
                .is_some_and(|crs| crs != "WGS84")
                || (boundary.is_some() && coordinate_system.as_deref() != Some("WGS84"))
            {
                return Err("围栏需显式声明 WGS84；未进行坐标转换".into());
            }
            let boundary = boundary.unwrap_or_else(|| current.boundary.clone());
            routing::validate_boundary(&boundary)?;
            let version = current.version + 1;
            state.odd_versions.push(OddVersion {
                version,
                speed_limit,
                synced: false,
                boundary,
                created_at: now(),
            });
            state.event(
                "odd",
                "warning",
                "odd",
                format!("ODD v{version} 已保存，尚未同步；新的路线规划被阻断"),
            );
            Ok((format!("ODD v{version} 已保存，等待同步"), None))
        }
        Command::SyncOdd { version } => {
            let odd = state.odd_versions.last_mut().unwrap();
            if version.is_some_and(|v| v != odd.version) {
                return Err("待同步 ODD 不是最新版本，请刷新后重试".into());
            }
            if odd.synced {
                return Err("当前版本已同步".into());
            }
            odd.synced = true;
            let version = odd.version;
            state.event(
                "odd",
                "info",
                "odd",
                format!("ODD v{version} 已获本地模拟供应商确认（非百度确认）"),
            );
            Ok(("模拟供应商已确认当前 ODD".into(), None))
        }
        Command::ImportRoute {
            name,
            coordinates,
            coordinate_system,
        } => {
            if coordinate_system != "WGS84" {
                return Err("首版仅接受显式 WGS84 坐标，未进行坐标转换".into());
            }
            if name.trim().is_empty()
                || name.chars().count() > 80
                || coordinates.len() < 2
                || coordinates.len() > 2000
            {
                return Err("路线名称或点数无效（2–2000 点）".into());
            }
            if !routing::route_inside(&coordinates, &state.odd_versions.last().unwrap().boundary) {
                return Err("路线存在非法坐标或整段超出 ODD 边界".into());
            }
            if coordinates
                .windows(2)
                .any(|p| routing::distance(p[0], p[1]) > 1500.0)
            {
                return Err("相邻路线点间距超过模拟场景限制".into());
            }
            if routing::length(&coordinates) < 1 {
                return Err("路线长度必须大于 0".into());
            }
            let import_id = id("import");
            state.imports.insert(
                0,
                MatchResult {
                    id: import_id.clone(),
                    name: name.trim().into(),
                    point_count: coordinates.len(),
                    distance_m: routing::length(&coordinates),
                    geometry: coordinates,
                    created_at: now(),
                    source: "geometry-validation-only".into(),
                    odd_version: Some(state.odd_versions.last().unwrap().version),
                },
            );
            state.event(
                "import",
                "info",
                &import_id,
                "WGS84 路线已导入并通过几何校验；未执行百度异源匹配",
            );
            Ok(("路线已导入；供应商语义匹配尚未接入".into(), Some(import_id)))
        }
    }
}

pub fn tick(state: &mut Platform) -> bool {
    if !state.running {
        return false;
    }
    if !state.hold_ack {
        let mut acks = vec![];
        for task in state.tasks.iter_mut().filter(|t| t.state == "pending") {
            task.ticks_remaining = task.ticks_remaining.saturating_sub(1);
            if task.ticks_remaining == 0 {
                acks.push((task.id.clone(), task.session_id.clone(), task.revision));
            }
        }
        for (task_id, session_id, revision) in acks {
            let Some(index) = state.sessions.iter().position(|s| s.id == session_id) else {
                continue;
            };
            let session = &mut state.sessions[index];
            let task = state.tasks.iter_mut().find(|t| t.id == task_id).unwrap();
            if session.pending_revision != Some(revision) || session.state == "cancelled" {
                task.state = "stale".into();
                continue;
            }
            let current_odd = state.odd_versions.last().unwrap();
            let route = session
                .routes
                .iter()
                .find(|r| r.revision == revision)
                .unwrap();
            if !current_odd.synced || route.odd_version != current_odd.version {
                task.state = "blocked".into();
                session.pending_revision = None;
                session.state = if session.active_revision.is_some() {
                    "active"
                } else {
                    "planned"
                }
                .into();
                state.event(
                    "dispatch",
                    "error",
                    &session_id,
                    "ODD 版本已改变；拒绝激活待确认路线，未切换执行版本",
                );
                continue;
            }
            if !routing::route_inside(&route.geometry, &current_odd.boundary) {
                task.state = "blocked".into();
                session.pending_revision = None;
                session.state = if session.active_revision.is_some() {
                    "active"
                } else {
                    "planned"
                }
                .into();
                state.event("dispatch", "error", &session_id, "待确认路线越界；拒绝激活");
                continue;
            }
            task.state = "acked".into();
            session.active_revision = Some(revision);
            session.pending_revision = None;
            session.state = "active".into();
            session.progress = 0.0;
            if let Some(v) = state
                .vehicles
                .iter_mut()
                .find(|v| v.id == session.vehicle_id)
            {
                v.state = "driving".into();
            }
            if let Some(o) = state.orders.iter_mut().find(|o| o.id == session.order_id) {
                o.state = "executing".into();
            }
            state.event(
                "ack",
                "info",
                &session_id,
                format!("模拟车端 ACK 已确认，路线 v{revision} 开始执行"),
            );
        }
    }
    let mut arrivals = vec![];
    for session in state.sessions.iter_mut().filter(|s| s.state == "active") {
        let route = session
            .routes
            .iter()
            .find(|r| Some(r.revision) == session.active_revision)
            .unwrap();
        let limit = state
            .odd_versions
            .iter()
            .find(|odd| odd.version == route.odd_version)
            .unwrap()
            .speed_limit as f64;
        // One simulator second represents eight seconds of travel.
        session.progress =
            (session.progress + (limit / 3.6 * 8.0) / (route.distance_m.max(1) as f64)).min(1.0);
        let v = state
            .vehicles
            .iter_mut()
            .find(|v| v.id == session.vehicle_id)
            .unwrap();
        v.position = routing::interpolate(&route.geometry, session.progress);
        v.speed = limit;
        v.observed_at = now();
        if session.progress >= 1.0 {
            session.state = "arrived".into();
            v.node = *route.nodes.last().unwrap();
            v.state = "idle".into();
            v.session_id = None;
            v.speed = 0.0;
            if let Some(o) = state.orders.iter_mut().find(|o| o.id == session.order_id) {
                o.state = "arrived".into();
            }
            arrivals.push(session.id.clone());
        }
    }
    for session_id in arrivals {
        state.event(
            "arrival",
            "info",
            &session_id,
            "车辆已到达目的地；订单等待调度员确认履约",
        );
    }
    true
}

#[cfg(test)]
mod tests {
    use super::*;

    fn active(state: &Platform) -> String {
        state
            .sessions
            .iter()
            .find(|s| s.state == "active")
            .unwrap()
            .id
            .clone()
    }

    #[test]
    fn new_route_waits_for_ack() {
        let mut s = seed();
        let id = active(&s);
        apply(
            &mut s,
            Command::Deviation {
                session_id: id.clone(),
            },
        )
        .unwrap();
        let session = s.sessions.iter().find(|v| v.id == id).unwrap();
        assert_eq!(session.active_revision, Some(1));
        assert_eq!(session.pending_revision, Some(2));
        s.running = true;
        s.hold_ack = true;
        tick(&mut s);
        tick(&mut s);
        assert_eq!(
            s.sessions
                .iter()
                .find(|v| v.id == id)
                .unwrap()
                .active_revision,
            Some(1)
        );
        s.hold_ack = false;
        tick(&mut s);
        tick(&mut s);
        assert_eq!(
            s.sessions
                .iter()
                .find(|v| v.id == id)
                .unwrap()
                .active_revision,
            Some(2)
        );
    }

    #[test]
    fn cannot_assign_twice() {
        let mut s = seed();
        assert!(
            apply(
                &mut s,
                Command::CreateOrder {
                    vehicle_id: "AV-01".into(),
                    destination: "station-11".into(),
                    cargo: "货物".into(),
                    priority: "normal".into()
                }
            )
            .is_err()
        );
    }

    #[test]
    fn arrival_is_not_fulfillment() {
        let mut s = seed();
        s.running = true;
        for _ in 0..200 {
            tick(&mut s);
        }
        assert!(s.orders.iter().all(|o| o.state == "arrived"));
        let id = s.orders[0].id.clone();
        apply(
            &mut s,
            Command::CompleteOrder {
                order_id: id.clone(),
            },
        )
        .unwrap();
        assert_eq!(
            s.orders.iter().find(|o| o.id == id).unwrap().state,
            "completed"
        );
    }

    #[test]
    fn new_odd_blocks_old_pending_ack() {
        let mut s = seed();
        let pending = s
            .sessions
            .iter()
            .find(|v| v.state == "waiting_ack")
            .unwrap()
            .id
            .clone();
        apply(
            &mut s,
            Command::SaveOdd {
                speed_limit: 10,
                boundary: None,
                coordinate_system: None,
                base_version: None,
            },
        )
        .unwrap();
        s.running = true;
        tick(&mut s);
        tick(&mut s);
        assert_eq!(
            s.sessions
                .iter()
                .find(|v| v.id == pending)
                .unwrap()
                .active_revision,
            None
        );
        assert!(
            s.tasks
                .iter()
                .any(|t| t.session_id == pending && t.state == "blocked")
        );
    }

    #[test]
    fn routing_failure_does_not_replace_route() {
        let mut s = seed();
        let id = active(&s);
        s.fail_routing = true;
        apply(
            &mut s,
            Command::Deviation {
                session_id: id.clone(),
            },
        )
        .unwrap();
        assert_eq!(
            s.sessions.iter().find(|v| v.id == id).unwrap().routes.len(),
            1
        );
        assert!(s.events.iter().any(|e| e.level == "error"));
    }

    #[test]
    fn unknown_crs_and_outside_points_rejected() {
        let mut s = seed();
        for (coordinates, coordinate_system) in [
            (vec![[0.0, 0.0], [1.0, 1.0]], "WGS84"),
            (vec![routing::NODES[0], routing::NODES[1]], "GCJ02"),
        ] {
            assert!(
                apply(
                    &mut s,
                    Command::ImportRoute {
                        name: "test".into(),
                        coordinates,
                        coordinate_system: coordinate_system.into()
                    }
                )
                .is_err()
            );
        }
    }

    #[test]
    fn snapshot_round_trip_restores_pending_tasks() {
        let s = seed();
        let copy: Platform = serde_json::from_str(&serde_json::to_string(&s).unwrap()).unwrap();
        assert_eq!(s.tasks.len(), copy.tasks.len());
        assert_eq!(copy.vehicles.len(), 4);
    }

    #[test]
    fn graph_obeys_blocked_link() {
        let route = routing::plan(0, 7, 1, 1, Some((0, 1)), &routing::boundary()).unwrap();
        assert!(!route.nodes.windows(2).any(|p| p == [0, 1] || p == [1, 0]));
        assert!(
            route
                .geometry
                .iter()
                .all(|p| routing::inside(*p, &routing::boundary()))
        );
    }

    fn save_odd(
        speed_limit: u8,
        boundary: Option<Vec<Position>>,
        base_version: Option<u32>,
    ) -> Command {
        Command::SaveOdd {
            speed_limit,
            coordinate_system: boundary.as_ref().map(|_| "WGS84".into()),
            boundary,
            base_version,
        }
    }

    #[test]
    fn geometry_versions_are_validated_and_retained() {
        let mut s = seed();
        let original = serde_json::to_string(&s).unwrap();
        let mut bad = routing::boundary();
        bad.pop();
        assert!(apply(&mut s, save_odd(10, Some(bad), Some(1))).is_err());
        assert_eq!(serde_json::to_string(&s).unwrap(), original);
        let mut edited = routing::boundary();
        edited[1][0] = 111.850;
        edited[2][0] = 111.850;
        apply(&mut s, save_odd(10, Some(edited.clone()), Some(1))).unwrap();
        assert_eq!(s.odd_versions[0].boundary, routing::boundary());
        assert_eq!(s.odd_versions[1].boundary, edited);
        apply(&mut s, save_odd(12, None, Some(2))).unwrap();
        assert_eq!(s.odd_versions[2].boundary, edited);
        assert!(!s.odd_versions[2].synced);
        assert!(apply(&mut s, save_odd(14, None, Some(2))).is_err());
        assert!(apply(&mut s, Command::SyncOdd { version: Some(2) }).is_err());
        apply(&mut s, Command::SyncOdd { version: Some(3) }).unwrap();
    }

    #[test]
    fn explicit_wgs84_is_required_for_geometry() {
        let mut s = seed();
        for crs in [None, Some("GCJ02".into())] {
            assert!(
                apply(
                    &mut s,
                    Command::SaveOdd {
                        speed_limit: 10,
                        boundary: Some(routing::boundary()),
                        coordinate_system: crs,
                        base_version: Some(1),
                    }
                )
                .is_err()
            );
        }
        assert_eq!(s.odd_versions.len(), 1);
    }

    #[test]
    fn refresh_recovers_old_odd_in_same_session() {
        let mut s = seed();
        let pending = s
            .sessions
            .iter()
            .find(|v| v.state == "waiting_ack")
            .unwrap()
            .id
            .clone();
        apply(&mut s, save_odd(10, None, Some(1))).unwrap();
        assert!(
            apply(
                &mut s,
                Command::RefreshRoute {
                    session_id: pending.clone()
                }
            )
            .is_err()
        );
        apply(&mut s, Command::SyncOdd { version: Some(2) }).unwrap();
        apply(
            &mut s,
            Command::RefreshRoute {
                session_id: pending.clone(),
            },
        )
        .unwrap();
        let si = session_index(&s, &pending).unwrap();
        assert_eq!(s.sessions[si].routes.len(), 2);
        assert_eq!(s.sessions[si].routes[1].odd_version, 2);
        assert_eq!(s.sessions[si].state, "planned");
        assert!(
            s.tasks
                .iter()
                .any(|t| t.session_id == pending && t.state == "superseded")
        );
        s.running = true;
        tick(&mut s);
        tick(&mut s);
        assert_eq!(s.sessions[si].active_revision, None);
        apply(
            &mut s,
            Command::Dispatch {
                session_id: pending.clone(),
            },
        )
        .unwrap();
        tick(&mut s);
        tick(&mut s);
        assert_eq!(s.sessions[si].active_revision, Some(2));
        assert!(
            apply(
                &mut s,
                Command::RefreshRoute {
                    session_id: pending
                }
            )
            .is_err()
        );
    }

    #[test]
    fn failed_refresh_preserves_pending_task() {
        let mut s = seed();
        let pending = s
            .sessions
            .iter()
            .find(|v| v.state == "waiting_ack")
            .unwrap()
            .id
            .clone();
        s.fail_routing = true;
        let before = serde_json::to_string(&s).unwrap();
        assert!(
            apply(
                &mut s,
                Command::RefreshRoute {
                    session_id: pending
                }
            )
            .is_err()
        );
        assert_eq!(before, serde_json::to_string(&s).unwrap());
    }

    #[test]
    fn active_routes_use_pinned_speed_and_odds() {
        let mut s = seed();
        let sid = active(&s);
        apply(&mut s, save_odd(5, None, Some(1))).unwrap();
        s.running = true;
        tick(&mut s);
        let session = &s.sessions[session_index(&s, &sid).unwrap()];
        let vehicle = s
            .vehicles
            .iter()
            .find(|v| v.id == session.vehicle_id)
            .unwrap();
        assert_eq!(session.active_revision, Some(1));
        assert_eq!(vehicle.speed, 15.0);
    }

    #[test]
    fn concave_odd_is_enforced_on_import_and_replan() {
        let mut s = seed();
        apply(
            &mut s,
            save_odd(10, Some(routing::tests::concave_boundary()), Some(1)),
        )
        .unwrap();
        apply(&mut s, Command::SyncOdd { version: Some(2) }).unwrap();
        assert!(
            apply(
                &mut s,
                Command::ImportRoute {
                    name: "crosses notch".into(),
                    coordinates: vec![routing::NODES[8], routing::NODES[11]],
                    coordinate_system: "WGS84".into(),
                }
            )
            .is_err()
        );
        let sid = active(&s);
        apply(
            &mut s,
            Command::Deviation {
                session_id: sid.clone(),
            },
        )
        .unwrap();
        let si = session_index(&s, &sid).unwrap();
        let new_route = s.sessions[si].routes.last().unwrap();
        assert_eq!(new_route.odd_version, 2);
        assert!(routing::route_inside(
            &new_route.geometry,
            &s.odd_versions[1].boundary
        ));
        let current = s
            .vehicles
            .iter()
            .find(|v| v.id == s.sessions[si].vehicle_id)
            .unwrap()
            .position;
        assert_eq!(new_route.geometry[0], current);
    }

    #[test]
    fn legacy_import_without_odd_version_is_explicitly_unknown() {
        let mut s = seed();
        apply(
            &mut s,
            Command::ImportRoute {
                name: "legacy".into(),
                coordinates: vec![routing::NODES[0], routing::NODES[1]],
                coordinate_system: "WGS84".into(),
            },
        )
        .unwrap();
        let mut document = serde_json::to_value(&s).unwrap();
        document["imports"][0]
            .as_object_mut()
            .unwrap()
            .remove("odd_version");
        let restored: Platform = serde_json::from_value(document).unwrap();
        assert_eq!(restored.imports[0].odd_version, None);
        assert_eq!(s.imports[0].odd_version, Some(1));
    }

    #[test]
    fn infeasible_new_boundary_does_not_mutate_existing_pending_route() {
        let mut s = seed();
        let sid = s
            .sessions
            .iter()
            .find(|v| v.state == "waiting_ack")
            .unwrap()
            .id
            .clone();
        let ring = vec![
            [111.8375, 21.6928],
            [111.841, 21.6928],
            [111.841, 21.7012],
            [111.8375, 21.7012],
            [111.8375, 21.6928],
        ];
        apply(&mut s, save_odd(10, Some(ring), Some(1))).unwrap();
        apply(&mut s, Command::SyncOdd { version: Some(2) }).unwrap();
        let previous = serde_json::to_string(&s).unwrap();
        assert!(apply(&mut s, Command::RefreshRoute { session_id: sid }).is_err());
        assert_eq!(previous, serde_json::to_string(&s).unwrap());
    }
}
