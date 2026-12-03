use crate::domain::events::{EventKind, EventLevel};
use crate::{
    application::{
        contracts::Command,
        snapshot::*,
        workflows::{apply, tick},
    },
    domain::geometry as routing,
};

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
        .map(|(node, n, plate, battery)| {
            Vehicle::simulated(
                format!("AV-{n}"),
                format!("无人运输车 {n}"),
                format!("SIM-{plate}"),
                *battery,
                *node,
                routing::NODES[*node],
            )
        })
        .collect(),
        orders: vec![],
        sessions: vec![],
        tasks: vec![],
        events: vec![],
        imports: vec![],
        stations,
        odd_versions: vec![OddVersion::initial(15, routing::boundary()).unwrap()],
    };
    state.event(
        EventKind::System,
        EventLevel::Info,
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
    tick(&mut state).unwrap();
    tick(&mut state).unwrap();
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
