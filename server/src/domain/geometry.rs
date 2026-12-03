use super::{
    navigation::RoutePlan,
    shared::{Position, id},
};
use geo::{Area, Contains, Coord, Intersects, LineString, Point, Polygon, Validation};
use petgraph::{algo::astar, graph::UnGraph};

pub const NODES: [Position; 12] = [
    [111.8390, 21.6942],
    [111.8420, 21.6942],
    [111.8450, 21.6942],
    [111.8480, 21.6942],
    [111.8390, 21.6970],
    [111.8420, 21.6970],
    [111.8450, 21.6970],
    [111.8480, 21.6970],
    [111.8390, 21.6998],
    [111.8420, 21.6998],
    [111.8450, 21.6998],
    [111.8480, 21.6998],
];

pub const EDGES: [(usize, usize); 17] = [
    (0, 1),
    (1, 2),
    (2, 3),
    (4, 5),
    (5, 6),
    (6, 7),
    (8, 9),
    (9, 10),
    (10, 11),
    (0, 4),
    (4, 8),
    (1, 5),
    (5, 9),
    (2, 6),
    (6, 10),
    (3, 7),
    (7, 11),
];

pub fn boundary() -> Vec<Position> {
    vec![
        [111.8375, 21.6928],
        [111.8495, 21.6928],
        [111.8495, 21.7012],
        [111.8375, 21.7012],
        [111.8375, 21.6928],
    ]
}

fn line(points: &[Position]) -> LineString {
    LineString::new(points.iter().map(|p| Coord { x: p[0], y: p[1] }).collect())
}

fn polygon(boundary: &[Position]) -> Polygon {
    Polygon::new(line(boundary), vec![])
}

pub fn validate_boundary(boundary: &[Position]) -> Result<(), String> {
    if !(4..=257).contains(&boundary.len()) || boundary.first() != boundary.last() {
        return Err("围栏须为闭合单环 Polygon，包含 3–256 个顶点".into());
    }
    if boundary.iter().any(|p| {
        !p.iter().all(|n| n.is_finite())
            || !(111.835..=111.853).contains(&p[0])
            || !(21.690..=21.704).contains(&p[1])
    }) {
        return Err("围栏含非法坐标或超出当前模拟园区范围".into());
    }
    let polygon = polygon(boundary);
    if boundary.windows(2).any(|p| p[0] == p[1])
        || !polygon.is_valid()
        || polygon.unsigned_area() < 1e-10
    {
        return Err("围栏自相交、顶点重复或面积无效".into());
    }
    Ok(())
}

pub fn inside(position: Position, boundary: &[Position]) -> bool {
    position.iter().all(|n| n.is_finite())
        && polygon(boundary).contains(&Point::new(position[0], position[1]))
}

pub fn route_inside(points: &[Position], boundary: &[Position]) -> bool {
    if points.len() < 2 || !points.iter().all(|p| inside(*p, boundary)) {
        return false;
    }
    let polygon = polygon(boundary);
    let route = line(points);
    polygon.contains(&route) && !polygon.exterior().intersects(&route)
}

pub fn distance(a: Position, b: Position) -> f64 {
    let lat = ((a[1] + b[1]) / 2.0).to_radians();
    let x = (a[0] - b[0]).to_radians() * lat.cos();
    let y = (a[1] - b[1]).to_radians();
    (x * x + y * y).sqrt() * 6_371_000.0
}

pub fn length(points: &[Position]) -> u32 {
    points
        .windows(2)
        .map(|pair| distance(pair[0], pair[1]))
        .sum::<f64>()
        .round() as u32
}

pub fn plan(
    start: usize,
    end: usize,
    revision: u32,
    odd_version: u32,
    blocked: Option<(usize, usize)>,
    boundary: &[Position],
) -> Result<RoutePlan, String> {
    if start >= NODES.len() || end >= NODES.len() || start == end {
        return Err("起终点无效或相同".into());
    }
    if !inside(NODES[start], boundary) || !inside(NODES[end], boundary) {
        return Err("起终点超出当前 ODD 范围".into());
    }
    let mut graph = UnGraph::<(), f64>::new_undirected();
    let indices: Vec<_> = NODES.iter().map(|_| graph.add_node(())).collect();
    for (a, b) in EDGES {
        if blocked.is_some_and(|(x, y)| (a == x && b == y) || (a == y && b == x))
            || !route_inside(&[NODES[a], NODES[b]], boundary)
        {
            continue;
        }
        graph.add_edge(indices[a], indices[b], distance(NODES[a], NODES[b]));
    }
    let (_, path) = astar(
        &graph,
        indices[start],
        |n| n == indices[end],
        |e| *e.weight(),
        |_| 0.0,
    )
    .ok_or("模拟路网无可用路线")?;
    let nodes: Vec<_> = path.iter().map(|n| n.index()).collect();
    let geometry: Vec<_> = nodes.iter().map(|&n| NODES[n]).collect();
    Ok(RoutePlan {
        revision,
        odd_version,
        distance_m: length(&geometry),
        geometry,
        nodes,
        provider: "local-graph-simulator".into(),
        session_reference: id("sim-session"),
        route_reference: id("sim-route"),
    })
}

pub fn interpolate(points: &[Position], progress: f64) -> Position {
    let total: f64 = points.windows(2).map(|p| distance(p[0], p[1])).sum();
    let mut remaining = progress.clamp(0.0, 1.0) * total;
    for pair in points.windows(2) {
        let d = distance(pair[0], pair[1]);
        if remaining <= d && d > 0.0 {
            let f = remaining / d;
            return [
                pair[0][0] + (pair[1][0] - pair[0][0]) * f,
                pair[0][1] + (pair[1][1] - pair[0][1]) * f,
            ];
        }
        remaining -= d;
    }
    *points.last().unwrap_or(&NODES[0])
}

pub fn nearest(position: Position) -> usize {
    NODES
        .iter()
        .enumerate()
        .min_by(|(_, a), (_, b)| distance(**a, position).total_cmp(&distance(**b, position)))
        .unwrap()
        .0
}

#[cfg(test)]
pub(crate) mod tests {
    use super::*;

    pub fn concave_boundary() -> Vec<Position> {
        vec![
            [111.8375, 21.6928],
            [111.8495, 21.6928],
            [111.8495, 21.7012],
            [111.844, 21.7012],
            [111.844, 21.696],
            [111.843, 21.696],
            [111.843, 21.7012],
            [111.8375, 21.7012],
            [111.8375, 21.6928],
        ]
    }

    #[test]
    fn rejects_invalid_rings() {
        let bowtie = vec![
            [111.839, 21.694],
            [111.848, 21.700],
            [111.839, 21.700],
            [111.848, 21.694],
            [111.839, 21.694],
        ];
        let collinear = vec![
            [111.839, 21.694],
            [111.840, 21.694],
            [111.841, 21.694],
            [111.839, 21.694],
        ];
        let mut duplicate = boundary();
        duplicate.insert(1, duplicate[0]);
        let mut unclosed = boundary();
        unclosed.pop();
        let mut outside = boundary();
        outside[1][0] = 180.0;
        let mut invalid_number = boundary();
        invalid_number[1][0] = f64::NAN;
        for ring in [
            bowtie,
            collinear,
            duplicate,
            unclosed,
            outside,
            invalid_number,
            vec![[111.839, 21.694]; 258],
        ] {
            assert!(validate_boundary(&ring).is_err());
        }
        assert!(validate_boundary(&boundary()).is_ok());
        assert!(validate_boundary(&concave_boundary()).is_ok());
    }

    #[test]
    fn route_with_inside_vertices_may_cross_outside() {
        let ring = concave_boundary();
        let direct = [NODES[8], NODES[11]];
        assert!(direct.iter().all(|p| inside(*p, &ring)));
        assert!(!route_inside(&direct, &ring));
        let detour = plan(8, 11, 1, 1, None, &ring).unwrap();
        assert!(route_inside(&detour.geometry, &ring));
        assert!(detour.nodes.contains(&1));
        assert!(detour.nodes.contains(&2));
    }

    #[test]
    fn boundary_contacts_are_not_valid_routes() {
        let ring = boundary();
        assert!(!route_inside(&[ring[0], NODES[0]], &ring));
        assert!(
            plan(
                0,
                11,
                1,
                1,
                None,
                &[
                    [111.8375, 21.6928],
                    [111.843, 21.6928],
                    [111.843, 21.7012],
                    [111.8375, 21.7012],
                    [111.8375, 21.6928],
                ]
            )
            .is_err()
        );
    }
}
