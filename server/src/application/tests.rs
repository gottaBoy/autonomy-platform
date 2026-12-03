use super::*;
use crate::infrastructure::seed::seed;

fn active(state: &Platform) -> String {
    state
        .sessions
        .iter()
        .find(|s| s.state() == "active")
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
    assert_eq!(session.active_revision(), Some(1));
    assert_eq!(session.pending_revision(), Some(2));
    s.running = true;
    s.hold_ack = true;
    tick(&mut s).unwrap();
    tick(&mut s).unwrap();
    assert_eq!(
        s.sessions
            .iter()
            .find(|v| v.id == id)
            .unwrap()
            .active_revision(),
        Some(1)
    );
    s.hold_ack = false;
    tick(&mut s).unwrap();
    tick(&mut s).unwrap();
    assert_eq!(
        s.sessions
            .iter()
            .find(|v| v.id == id)
            .unwrap()
            .active_revision(),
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
        tick(&mut s).unwrap();
    }
    assert!(s.orders.iter().all(|o| o.state() == "arrived"));
    let id = s.orders[0].id.clone();
    apply(
        &mut s,
        Command::CompleteOrder {
            order_id: id.clone(),
        },
    )
    .unwrap();
    assert_eq!(
        s.orders.iter().find(|o| o.id == id).unwrap().state(),
        "completed"
    );
}

#[test]
fn new_odd_blocks_old_pending_ack() {
    let mut s = seed();
    let pending = s
        .sessions
        .iter()
        .find(|v| v.state() == "waiting_ack")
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
    tick(&mut s).unwrap();
    tick(&mut s).unwrap();
    assert_eq!(
        s.sessions
            .iter()
            .find(|v| v.id == pending)
            .unwrap()
            .active_revision(),
        None
    );
    assert!(
        s.tasks
            .iter()
            .any(|t| t.session_id == pending && t.state() == "blocked")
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
        s.sessions
            .iter()
            .find(|v| v.id == id)
            .unwrap()
            .routes()
            .len(),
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
    assert!(!s.odd_versions[2].synced());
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
        .find(|v| v.state() == "waiting_ack")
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
    assert_eq!(s.sessions[si].routes().len(), 2);
    assert_eq!(s.sessions[si].routes()[1].odd_version, 2);
    assert_eq!(s.sessions[si].state(), "planned");
    assert!(
        s.tasks
            .iter()
            .any(|t| t.session_id == pending && t.state() == "superseded")
    );
    s.running = true;
    tick(&mut s).unwrap();
    tick(&mut s).unwrap();
    assert_eq!(s.sessions[si].active_revision(), None);
    apply(
        &mut s,
        Command::Dispatch {
            session_id: pending.clone(),
        },
    )
    .unwrap();
    tick(&mut s).unwrap();
    tick(&mut s).unwrap();
    assert_eq!(s.sessions[si].active_revision(), Some(2));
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
        .find(|v| v.state() == "waiting_ack")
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
    tick(&mut s).unwrap();
    let session = &s.sessions[session_index(&s, &sid).unwrap()];
    let vehicle = s
        .vehicles
        .iter()
        .find(|v| v.id == session.vehicle_id)
        .unwrap();
    assert_eq!(session.active_revision(), Some(1));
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
    let new_route = s.sessions[si].routes().last().unwrap();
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
        .find(|v| v.state() == "waiting_ack")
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
