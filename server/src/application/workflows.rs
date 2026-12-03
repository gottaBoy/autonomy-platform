use crate::domain::events::{DomainEvent, EventKind, EventLevel};
use crate::{
    application::{contracts::*, snapshot::*},
    domain::{geometry as routing, shared::*},
};

fn session_index(state: &Platform, id: &str) -> DomainResult<usize> {
    state
        .sessions
        .iter()
        .position(|s| s.id == id)
        .ok_or("导航会话不存在".into())
}

fn enqueue(state: &mut Platform, index: usize) -> DomainResult<()> {
    let task = state.sessions[index].queue_latest()?;
    let (session_id, revision) = (task.session_id.clone(), task.revision);
    state.tasks.push(task);
    state.event(
        EventKind::Dispatch,
        EventLevel::Info,
        &session_id,
        format!("路线 v{revision} 已进入投递队列，等待模拟车端 ACK"),
    );
    Ok(())
}

/// Application coordination only; aggregate methods own legal state transitions.
pub fn apply(state: &mut Platform, command: Command) -> DomainResult<(String, Option<String>)> {
    match command {
        Command::CreateOrder {
            vehicle_id,
            destination,
            cargo,
            priority,
        } => {
            let v = state
                .vehicles
                .iter()
                .find(|v| v.id == vehicle_id)
                .ok_or("车辆不存在")?;
            v.ensure_available()?;
            let target = state
                .stations
                .iter()
                .find(|s| s.id == destination)
                .ok_or("目的站点不存在")?;
            let odd = state.odd_versions.last().ok_or("ODD 版本不存在")?;
            odd.ensure_planning("当前 ODD 版本尚未同步，不能规划路线")?;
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
            let session_id = id("nav");
            let order = Order::plan(
                vehicle_id.clone(),
                origin,
                target.name.clone(),
                &cargo,
                priority,
                session_id.clone(),
            )?;
            let order_id = order.id.clone();
            state
                .vehicles
                .iter_mut()
                .find(|v| v.id == vehicle_id)
                .unwrap()
                .reserve(&session_id)?;
            state.orders.insert(0, order);
            state.sessions.insert(
                0,
                Session::planned(session_id.clone(), order_id.clone(), vehicle_id, route)?,
            );
            state.event(
                EventKind::Order,
                EventLevel::Info,
                &order_id,
                "订单已创建，ODD 检查通过，模拟路线 v1 已生成",
            );
            Ok(("订单与路线已创建".into(), Some(session_id)))
        }
        Command::Dispatch { session_id } => {
            let i = session_index(state, &session_id)?;
            state.sessions[i].ensure_dispatchable()?;
            let odd = state.odd_versions.last().ok_or("ODD 版本不存在")?;
            let route = state.sessions[i].latest();
            if !odd.synced() || route.odd_version != odd.version {
                return Err("ODD 已更新或未同步，请同步后在原会话重新规划".into());
            }
            if !odd.permits(route.odd_version, &route.geometry) {
                return Err("路线越界，不能下发".into());
            }
            enqueue(state, i)?;
            Ok(("路线已下发，等待模拟车端确认".into(), Some(session_id)))
        }
        Command::RefreshRoute { session_id } => {
            let i = session_index(state, &session_id)?;
            let session = &state.sessions[i];
            session.ensure_refreshable()?;
            let odd = state.odd_versions.last().ok_or("ODD 版本不存在")?;
            odd.ensure_planning("当前 ODD 尚未同步，不能重新规划")?;
            if state.fail_routing {
                return Err("模拟算路服务不可用；原路线和投递任务保持不变".into());
            }
            let vehicle = state
                .vehicles
                .iter()
                .find(|v| v.id == session.vehicle_id)
                .ok_or("车辆不存在")?;
            let previous = session.latest();
            let revision = previous.revision + 1;
            let odd_version = odd.version;
            let route = routing::plan(
                vehicle.node,
                *previous.nodes.last().ok_or("路线终点不存在")?,
                revision,
                odd_version,
                None,
                &odd.boundary,
            )?;
            state.sessions[i].replace_plan(route)?;
            for task in state
                .tasks
                .iter_mut()
                .filter(|t| t.session_id == session_id)
            {
                task.supersede();
            }
            state.event(EventKind::Replan, EventLevel::Info,&session_id,format!("原会话路线 v{revision} 已按 ODD v{odd_version} 重新规划；旧投递任务已撤销，等待重新下发"));
            Ok((
                format!("路线 v{revision} 已生成，等待下发"),
                Some(session_id),
            ))
        }
        Command::Deviation { session_id } => {
            let i = session_index(state, &session_id)?;
            let session = &state.sessions[i];
            session.ensure_deviation()?;
            let odd = state.odd_versions.last().ok_or("ODD 版本不存在")?;
            odd.ensure_planning("ODD 尚未同步，阻断重算投递")?;
            if state.fail_routing {
                state.event(
                    EventKind::Replan,
                    EventLevel::Error,
                    &session_id,
                    "偏航重算失败：模拟算路服务不可用；保留当前路线，未投递新路线",
                );
                return Ok((
                    "已记录重算失败，当前路线版本未切换".into(),
                    Some(session_id),
                ));
            }
            let active = session.active_route().ok_or("活动路线不存在")?;
            let vehicle = state
                .vehicles
                .iter()
                .find(|v| v.id == session.vehicle_id)
                .ok_or("车辆不存在")?;
            let end = *active.nodes.last().ok_or("路线终点不存在")?;
            let mut start = routing::nearest(vehicle.position);
            if start == end {
                start = active.nodes[active.nodes.len() - 2];
            }
            let blocked = active
                .nodes
                .windows(2)
                .find(|p| p[0] == start || p[1] == start)
                .map(|p| (p[0], p[1]));
            let revision = session.latest().revision + 1;
            let mut route =
                routing::plan(start, end, revision, odd.version, blocked, &odd.boundary)?;
            if route.geometry.first() != Some(&vehicle.position) {
                route.geometry.insert(0, vehicle.position);
                if !routing::route_inside(&route.geometry, &odd.boundary) {
                    return Err("车辆当前位置无法在 ODD 内连接新路线；保留当前版本".into());
                }
                route.distance_m = routing::length(&route.geometry);
            }
            state.sessions[i].deviate(route)?;
            if let Some(vehicle) = state
                .vehicles
                .iter_mut()
                .find(|v| v.session_id() == Some(&session_id))
            {
                vehicle.pause();
            }
            state.event(
                EventKind::Deviation,
                EventLevel::Warning,
                &session_id,
                "模拟车端报告偏航，已规避一段原路线；新版本确认前保持原版本",
            );
            enqueue(state, i)?;
            Ok((
                format!("偏航已记录，路线 v{revision} 等待确认"),
                Some(session_id),
            ))
        }
        Command::CompleteOrder { order_id } => {
            let event = state
                .orders
                .iter_mut()
                .find(|o| o.id == order_id)
                .ok_or("订单不存在")?
                .complete()?;
            state.record(event);
            Ok(("已确认履约完成".into(), Some(order_id)))
        }
        Command::CancelOrder { order_id } => {
            let oi = state
                .orders
                .iter()
                .position(|o| o.id == order_id)
                .ok_or("订单不存在")?;
            let session_id = state.orders[oi].session_id.clone();
            let si = session_index(state, &session_id)?;
            let event = state.orders[oi].cancel(state.sessions[si].active_revision().is_some())?;
            state.sessions[si].cancel()?;
            for task in state
                .tasks
                .iter_mut()
                .filter(|t| t.session_id == session_id)
            {
                task.cancel();
            }
            if let Some(v) = state
                .vehicles
                .iter_mut()
                .find(|v| v.session_id() == Some(&session_id))
            {
                v.release(&session_id)?;
            }
            state.record(event);
            Ok(("订单已取消".into(), Some(order_id)))
        }
        Command::SetSimulation { running } => {
            state.running = running;
            if !running {
                for v in &mut state.vehicles {
                    v.pause();
                }
            }
            state.event(
                EventKind::Simulation,
                EventLevel::Info,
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
                EventKind::Simulation,
                EventLevel::Warning,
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
            let next = state.odd_versions.last().ok_or("ODD 版本不存在")?.revise(
                speed_limit,
                boundary,
                coordinate_system.as_deref(),
                base_version,
            )?;
            let version = next.version;
            state.odd_versions.push(next);
            state.event(
                EventKind::Odd,
                EventLevel::Warning,
                "odd",
                format!("ODD v{version} 已保存，尚未同步；新的路线规划被阻断"),
            );
            Ok((format!("ODD v{version} 已保存，等待同步"), None))
        }
        Command::SyncOdd { version } => {
            let odd = state.odd_versions.last_mut().ok_or("ODD 版本不存在")?;
            let event = odd.confirm(version)?;
            state.record(event);
            Ok(("模拟供应商已确认当前 ODD".into(), None))
        }
        Command::ImportRoute {
            name,
            coordinates,
            coordinate_system,
        } => {
            let odd = state.odd_versions.last().ok_or("ODD 版本不存在")?;
            let route = MatchResult::validate_import(&name, coordinates, &coordinate_system, odd)?;
            let import_id = route.id.clone();
            state.imports.insert(0, route);
            state.event(
                EventKind::Import,
                EventLevel::Info,
                &import_id,
                "WGS84 路线已导入并通过几何校验；未执行百度异源匹配",
            );
            Ok(("路线已导入；供应商语义匹配尚未接入".into(), Some(import_id)))
        }
    }
}

pub fn tick(state: &mut Platform) -> DomainResult<bool> {
    if !state.running {
        return Ok(false);
    }
    if !state.hold_ack {
        let mut acks = vec![];
        for task in &mut state.tasks {
            if task.elapse() {
                acks.push((task.id.clone(), task.session_id.clone(), task.revision));
            }
        }
        for (task_id, session_id, revision) in acks {
            let index = session_index(state, &session_id)?;
            let session = &mut state.sessions[index];
            let task = state
                .tasks
                .iter_mut()
                .find(|t| t.id == task_id)
                .ok_or("投递任务不存在")?;
            if !session.awaits(revision) {
                task.finish("stale")?;
                continue;
            }
            let route = session.route(revision).ok_or("待确认路线不存在")?;
            let odd = state.odd_versions.last().ok_or("ODD 版本不存在")?;
            let blocked = if !odd.synced() || route.odd_version != odd.version {
                Some("ODD 版本已改变；拒绝激活待确认路线，未切换执行版本")
            } else if !odd.permits(route.odd_version, &route.geometry) {
                Some("待确认路线越界；拒绝激活")
            } else {
                None
            };
            if let Some(message) = blocked {
                task.finish("blocked")?;
                session.block_pending();
                state.event(EventKind::Dispatch, EventLevel::Error, &session_id, message);
                continue;
            }
            let event = session.acknowledge(revision)?;
            task.finish("acked")?;
            state
                .vehicles
                .iter_mut()
                .find(|v| v.id == session.vehicle_id)
                .ok_or("车辆不存在")?
                .start(&session_id)?;
            state
                .orders
                .iter_mut()
                .find(|o| o.id == session.order_id)
                .ok_or("订单不存在")?
                .start()?;
            state.record(event);
        }
    }
    let mut arrivals = vec![];
    for session in state.sessions.iter_mut().filter(|s| s.state() == "active") {
        let route = session.active_route().ok_or("活动路线不存在")?;
        let node = *route.nodes.last().ok_or("路线终点不存在")?;
        let limit = state
            .odd_versions
            .iter()
            .find(|odd| odd.version == route.odd_version)
            .ok_or("执行路线 ODD 版本不存在")?
            .speed_limit;
        let (position, arrived) = session.advance(limit)?;
        let vehicle = state
            .vehicles
            .iter_mut()
            .find(|v| v.id == session.vehicle_id)
            .ok_or("车辆不存在")?;
        vehicle.observe(position, limit as f64);
        if arrived {
            vehicle.node = node;
            vehicle.release(&session.id)?;
            state
                .orders
                .iter_mut()
                .find(|o| o.id == session.order_id)
                .ok_or("订单不存在")?
                .arrive()?;
            arrivals.push(session.id.clone());
        }
    }
    for id in arrivals {
        state.record(DomainEvent::NavigationArrived { session_id: id });
    }
    Ok(true)
}

#[cfg(test)]
#[path = "tests.rs"]
mod tests;
