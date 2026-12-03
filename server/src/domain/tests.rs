use super::{
    events::DomainEvent, fleet::Vehicle, geometry, navigation::Session, odd::OddVersion,
    orders::Order,
};

fn session() -> Session {
    Session::planned(
        "session".into(),
        "order".into(),
        "vehicle".into(),
        geometry::plan(0, 7, 1, 1, None, &geometry::boundary()).unwrap(),
    )
    .unwrap()
}

#[test]
fn order_owns_fulfillment_and_cancellation_rules() {
    let mut order = Order::plan(
        "vehicle".into(),
        "A".into(),
        "B".into(),
        " cargo ",
        "normal".into(),
        "session".into(),
    )
    .unwrap();
    assert_eq!(order.cargo, "cargo");
    assert!(order.complete().is_err());
    assert!(order.arrive().is_err());
    order.start().unwrap();
    assert!(order.cancel(true).is_err());
    order.arrive().unwrap();
    assert_eq!(order.state(), "arrived");
    assert!(
        matches!(order.complete().unwrap(),DomainEvent::OrderFulfilled{order_id} if order_id==order.id)
    );
    assert!(order.complete().is_err());
    assert!(order.start().is_err());
}

#[test]
fn vehicle_reservation_can_only_be_released_by_its_owner() {
    let mut vehicle = Vehicle::simulated(
        "vehicle".into(),
        "Vehicle".into(),
        "SIM".into(),
        80,
        0,
        geometry::NODES[0],
    );
    vehicle.reserve("session").unwrap();
    assert!(vehicle.reserve("another").is_err());
    assert!(vehicle.start("another").is_err());
    assert!(vehicle.release("another").is_err());
    assert_eq!(vehicle.session_id(), Some("session"));
    vehicle.start("session").unwrap();
    vehicle.release("session").unwrap();
    assert!(vehicle.ensure_available().is_ok());
}

#[test]
fn navigation_ack_is_versioned_and_duplicate_ack_is_rejected() {
    let mut session = session();
    let mut task = session.queue_latest().unwrap();
    assert!(session.queue_latest().is_err());
    assert!(session.acknowledge(2).is_err());
    assert_eq!(session.active_revision(), None);
    assert_eq!(session.pending_revision(), Some(1));
    assert!(matches!(
        session.acknowledge(1).unwrap(),
        DomainEvent::RouteAcknowledged { revision: 1, .. }
    ));
    assert!(session.acknowledge(1).is_err());
    assert!(session.queue_latest().is_err());
    assert!(session.cancel().is_err());
    assert!(session.advance(15).is_ok());
    task.finish("acked").unwrap();
    assert!(task.finish("acked").is_err());
}

#[test]
fn session_rejects_revision_gaps_without_discarding_pending_route() {
    let mut session = session();
    session.queue_latest().unwrap();
    let before = serde_json::to_value(&session).unwrap();
    let route = geometry::plan(0, 7, 3, 1, None, &geometry::boundary()).unwrap();
    assert!(session.replace_plan(route).is_err());
    assert_eq!(serde_json::to_value(&session).unwrap(), before);
}

#[test]
fn odd_revision_is_immutable_and_confirmation_targets_latest_version() {
    let previous = OddVersion::initial(15, geometry::boundary()).unwrap();
    let before = serde_json::to_value(&previous).unwrap();
    let mut next = previous.revise(10, None, None, Some(1)).unwrap();
    assert_eq!(serde_json::to_value(&previous).unwrap(), before);
    assert!(!next.synced());
    assert!(next.confirm(Some(1)).is_err());
    assert!(matches!(
        next.confirm(Some(2)).unwrap(),
        DomainEvent::OddConfirmed { version: 2 }
    ));
    assert!(next.confirm(Some(2)).is_err());
}
