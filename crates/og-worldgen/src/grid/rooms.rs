//! A level from a room graph the game writes: each node becomes one of its
//! prefab rooms, placed beside a room it connects to, and each edge a
//! corridor that touches no other room or corridor, so the graph's edges
//! are the level's only ways between rooms. Locks and keys are the game's
//! data; the generator places the doors and reports which rooms a player
//! can reach from the start collecting keys on the way.

use og_core::procgen::weighted;
use og_core::{Error, ErrorKind, Result, Rng};
use std::collections::VecDeque;

/// A room's cells: `width` × `height`, row-major from the top. 0 is outside
/// the room (left as wall), 1 floor, 2 a door: floor where a corridor may
/// start (any floor cell when the room has none).
#[derive(Clone, Debug, PartialEq)]
pub struct RoomPrefab {
    pub width: u32,
    pub height: u32,
    pub cells: Vec<u8>,
    /// How often it is drawn among a node's prefabs.
    pub weight: f32,
}

/// A connection between two nodes; `lock` 0 is open, otherwise it needs
/// the key of that number.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomEdge {
    pub a: u32,
    pub b: u32,
    pub lock: u32,
}

/// What [`room_graph`] is asked for.
#[derive(Clone, Debug, PartialEq)]
pub struct RoomGraph {
    pub seed: u32,
    pub width: u32,
    pub height: u32,
    pub prefabs: Vec<RoomPrefab>,
    /// Per node, the prefabs it may take (empty: all of them).
    pub nodes: Vec<Vec<u32>>,
    pub edges: Vec<RoomEdge>,
    /// `(key, node)`: the node holding each key.
    pub keys: Vec<(u32, u32)>,
    /// The node the player starts in; it is placed at the centre.
    pub start: u32,
    /// The least and most wall cells between a room and the room it is
    /// placed beside.
    pub gap: [u32; 2],
    /// Wall cells kept between any two rooms and between a room and the edge.
    pub padding: u32,
    /// Tries before refusing, each on the seed's fork `attempt-<n>`.
    pub attempts: u32,
}

/// A placed room: its prefab and top-left cell.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlacedRoom {
    pub prefab: u32,
    pub x: u32,
    pub y: u32,
    pub width: u32,
    pub height: u32,
}

/// A locked edge's door: the middle cell of its corridor.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RoomDoor {
    pub edge: u32,
    pub x: u32,
    pub y: u32,
    pub lock: u32,
}

/// What [`room_graph`] made.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RoomLayout {
    /// One per node, in node order.
    pub rooms: Vec<PlacedRoom>,
    /// `width` × `height`, row-major from the top: 0 wall, 1 room floor,
    /// 2 corridor, 3 a locked edge's door.
    pub cells: Vec<u8>,
    /// Each edge's corridor cells (`y * width + x`), from node a's side.
    pub corridors: Vec<Vec<u32>>,
    pub doors: Vec<RoomDoor>,
    /// The nodes reachable from the start, in the order a player collecting
    /// every key reachable reaches them.
    pub order: Vec<u32>,
    /// Every node is in `order`.
    pub solvable: bool,
    /// The try that succeeded, from 1.
    pub attempt: u32,
}

const MAX_CELLS: u64 = 1 << 20;

fn invalid(reason: String) -> Error {
    Error::new(ErrorKind::Invalid, format!("room graph: {reason}"))
}

/// The level of `desc`'s graph: nodes are placed breadth first from the
/// start (edges in order), each beside the node that reached it, in a
/// direction, gap and offset drawn until it overlaps nothing; nodes the
/// graph does not reach are drawn anywhere. Then each edge's corridor is the
/// shortest 4-connected path of wall cells from beside a door of one room to
/// beside a door of the other whose cells touch (8-connected) no other room
/// or corridor. A failed placement or corridor restarts on a fork of the
/// seed, up to `attempts` tries.
pub fn room_graph(desc: &RoomGraph) -> Result<RoomLayout> {
    validate(desc)?;
    let root = Rng::new(desc.seed);
    let mut last = String::new();
    for attempt in 1..=desc.attempts.max(1) {
        let mut rng = if attempt == 1 {
            root
        } else {
            root.fork(&format!("attempt-{attempt}"))
        };
        match lay_out(desc, &mut rng) {
            Ok(mut layout) => {
                layout.attempt = attempt;
                return Ok(layout);
            }
            Err(reason) => last = reason,
        }
    }
    Err(invalid(format!(
        "no layout in {} tries; the last {last}",
        desc.attempts.max(1)
    )))
}

fn validate(desc: &RoomGraph) -> Result<()> {
    let cells = u64::from(desc.width) * u64::from(desc.height);
    if cells == 0 || cells > MAX_CELLS {
        return Err(invalid(format!(
            "the grid is {} x {}; it must have 1 to 1,048,576 cells",
            desc.width, desc.height
        )));
    }
    if desc.prefabs.is_empty() || desc.nodes.is_empty() || desc.nodes.len() > 1024 {
        return Err(invalid(
            "it needs at least one prefab and 1 to 1,024 nodes".into(),
        ));
    }
    for (i, p) in desc.prefabs.iter().enumerate() {
        if p.width == 0
            || p.height == 0
            || p.cells.len() as u64 != u64::from(p.width) * u64::from(p.height)
            || p.cells.iter().any(|&c| c > 2)
            || !p.cells.iter().any(|&c| c != 0)
        {
            return Err(invalid(format!(
                "prefab {i} needs width × height cells of 0, 1 or 2 with a floor"
            )));
        }
    }
    let n = desc.nodes.len() as u32;
    for (i, node) in desc.nodes.iter().enumerate() {
        if node.iter().any(|&p| p as usize >= desc.prefabs.len()) {
            return Err(invalid(format!("node {i} names a prefab past the last")));
        }
    }
    for (i, e) in desc.edges.iter().enumerate() {
        if e.a >= n || e.b >= n || e.a == e.b {
            return Err(invalid(format!("edge {i} needs two different nodes")));
        }
    }
    if desc.keys.iter().any(|&(_, node)| node >= n) || desc.start >= n {
        return Err(invalid(
            "a key or the start names a node past the last".into(),
        ));
    }
    if desc.gap[0] == 0 || desc.gap[0] > desc.gap[1] {
        return Err(invalid(format!(
            "gap [{}, {}] needs 1 <= least <= most",
            desc.gap[0], desc.gap[1]
        )));
    }
    Ok(())
}

/// The nodes in breadth-first order from the start, each with the node that
/// reached it, then the nodes the graph does not reach.
fn visit_order(desc: &RoomGraph) -> Vec<(usize, Option<usize>)> {
    let n = desc.nodes.len();
    let mut seen = vec![false; n];
    let mut out = Vec::with_capacity(n);
    let mut queue = VecDeque::from([(desc.start as usize, None)]);
    seen[desc.start as usize] = true;
    while let Some((node, parent)) = queue.pop_front() {
        out.push((node, parent));
        for e in &desc.edges {
            let (a, b) = (e.a as usize, e.b as usize);
            let other = if a == node {
                b
            } else if b == node {
                a
            } else {
                continue;
            };
            if !seen[other] {
                seen[other] = true;
                queue.push_back((other, Some(node)));
            }
        }
    }
    out.extend((0..n).filter(|&i| !seen[i]).map(|i| (i, None)));
    out
}

fn lay_out(desc: &RoomGraph, rng: &mut Rng) -> std::result::Result<RoomLayout, String> {
    let (w, h) = (desc.width as i64, desc.height as i64);
    let pad = i64::from(desc.padding);
    let mut placed: Vec<Option<PlacedRoom>> = vec![None; desc.nodes.len()];
    let overlaps = |placed: &[Option<PlacedRoom>], x: i64, y: i64, rw: i64, rh: i64| {
        x < pad
            || y < pad
            || x + rw + pad > w
            || y + rh + pad > h
            || placed.iter().flatten().any(|r| {
                x < i64::from(r.x) + i64::from(r.width) + pad
                    && i64::from(r.x) < x + rw + pad
                    && y < i64::from(r.y) + i64::from(r.height) + pad
                    && i64::from(r.y) < y + rh + pad
            })
    };
    for (node, parent) in visit_order(desc) {
        let choices: Vec<u32> = if desc.nodes[node].is_empty() {
            (0..desc.prefabs.len() as u32).collect()
        } else {
            desc.nodes[node].clone()
        };
        let weights: Vec<f64> = choices
            .iter()
            .map(|&p| f64::from(desc.prefabs[p as usize].weight))
            .collect();
        let prefab = choices[weighted(rng, &weights).unwrap_or(0)];
        let p = &desc.prefabs[prefab as usize];
        let (rw, rh) = (i64::from(p.width), i64::from(p.height));
        let mut at = None;
        if node == desc.start as usize {
            let (x, y) = ((w - rw) / 2, (h - rh) / 2);
            if !overlaps(&placed, x, y, rw, rh) {
                at = Some((x, y));
            }
        } else {
            for _ in 0..64 {
                let (x, y) = match parent.and_then(|q| placed[q]) {
                    Some(q) => {
                        let (qx, qy) = (i64::from(q.x), i64::from(q.y));
                        let (qw, qh) = (i64::from(q.width), i64::from(q.height));
                        let gap = rng.integer(i64::from(desc.gap[0]), i64::from(desc.gap[1]));
                        match rng.integer(0, 3) {
                            0 => (rng.integer(qx - rw + 1, qx + qw - 1), qy - gap - rh),
                            1 => (qx + qw + gap, rng.integer(qy - rh + 1, qy + qh - 1)),
                            2 => (rng.integer(qx - rw + 1, qx + qw - 1), qy + qh + gap),
                            _ => (qx - gap - rw, rng.integer(qy - rh + 1, qy + qh - 1)),
                        }
                    }
                    None => (
                        rng.integer(pad, (w - rw - pad).max(pad)),
                        rng.integer(pad, (h - rh - pad).max(pad)),
                    ),
                };
                if !overlaps(&placed, x, y, rw, rh) {
                    at = Some((x, y));
                    break;
                }
            }
        }
        let Some((x, y)) = at else {
            return Err(format!("could not place node {node}"));
        };
        placed[node] = Some(PlacedRoom {
            prefab,
            x: x as u32,
            y: y as u32,
            width: p.width,
            height: p.height,
        });
    }
    let rooms: Vec<PlacedRoom> = placed.into_iter().map(|r| r.expect("placed")).collect();

    let (wu, hu) = (desc.width as usize, desc.height as usize);
    let mut cells = vec![0u8; wu * hu];
    // Each cell's owner: -1 none, a node, or nodes + edge for a corridor.
    let mut owner = vec![-1i32; wu * hu];
    let mut doors_of: Vec<Vec<usize>> = Vec::with_capacity(rooms.len());
    for (i, r) in rooms.iter().enumerate() {
        let p = &desc.prefabs[r.prefab as usize];
        let has_doors = p.cells.contains(&2);
        let mut doors = Vec::new();
        for py in 0..p.height as usize {
            for px in 0..p.width as usize {
                let v = p.cells[py * p.width as usize + px];
                if v == 0 {
                    continue;
                }
                let g = (r.y as usize + py) * wu + r.x as usize + px;
                cells[g] = 1;
                owner[g] = i as i32;
                if v == 2 || !has_doors {
                    doors.push(g);
                }
            }
        }
        doors_of.push(doors);
    }

    let n = rooms.len() as i32;
    let mut corridors = Vec::with_capacity(desc.edges.len());
    let mut doors = Vec::new();
    let mut from = vec![usize::MAX; wu * hu];
    let mut stamp = vec![u32::MAX; wu * hu];
    for (e, edge) in desc.edges.iter().enumerate() {
        let (a, b) = (edge.a as i32, edge.b as i32);
        let open = |g: usize, owner: &[i32]| {
            if owner[g] != -1 {
                return false;
            }
            let (x, y) = ((g % wu) as i64, (g / wu) as i64);
            for dy in -1..=1 {
                for dx in -1..=1 {
                    let (nx, ny) = (x + dx, y + dy);
                    if nx < 0 || ny < 0 || nx >= wu as i64 || ny >= hu as i64 {
                        continue;
                    }
                    let o = owner[ny as usize * wu + nx as usize];
                    if o != -1 && o != a && o != b {
                        return false;
                    }
                }
            }
            true
        };
        let beside = |g: usize| {
            let (x, y) = (g % wu, g / wu);
            [
                (y > 0).then(|| g - wu),
                (x + 1 < wu).then(|| g + 1),
                (y + 1 < hu).then(|| g + wu),
                (x > 0).then(|| g - 1),
            ]
        };
        let mut goal = vec![false; wu * hu];
        for &d in &doors_of[b as usize] {
            for g in beside(d).into_iter().flatten() {
                if open(g, &owner) {
                    goal[g] = true;
                }
            }
        }
        let mut queue = VecDeque::new();
        for &d in &doors_of[a as usize] {
            for g in beside(d).into_iter().flatten() {
                if stamp[g] != e as u32 && open(g, &owner) {
                    stamp[g] = e as u32;
                    from[g] = usize::MAX;
                    queue.push_back(g);
                }
            }
        }
        let mut end = None;
        while let Some(g) = queue.pop_front() {
            if goal[g] {
                end = Some(g);
                break;
            }
            for nb in beside(g).into_iter().flatten() {
                if stamp[nb] != e as u32 && open(nb, &owner) {
                    stamp[nb] = e as u32;
                    from[nb] = g;
                    queue.push_back(nb);
                }
            }
        }
        let Some(mut g) = end else {
            return Err(format!("found no corridor for edge {e}"));
        };
        let mut path = vec![g];
        while from[g] != usize::MAX {
            g = from[g];
            path.push(g);
        }
        path.reverse();
        for &g in &path {
            cells[g] = 2;
            owner[g] = n + e as i32;
        }
        if edge.lock != 0 {
            let mid = path[path.len() / 2];
            cells[mid] = 3;
            doors.push(RoomDoor {
                edge: e as u32,
                x: (mid % wu) as u32,
                y: (mid / wu) as u32,
                lock: edge.lock,
            });
        }
        corridors.push(path.into_iter().map(|g| g as u32).collect());
    }

    let order = reach(desc);
    Ok(RoomLayout {
        solvable: order.len() == rooms.len(),
        rooms,
        cells,
        corridors,
        doors,
        order,
        attempt: 0,
    })
}

/// The nodes a player reaches from the start, crossing open edges and
/// locked edges whose key is in a node already reached, in the order they
/// are reached (edges scanned in order, again after each new node).
pub fn reach(desc: &RoomGraph) -> Vec<u32> {
    let n = desc.nodes.len();
    let mut reached = vec![false; n];
    let mut held: Vec<u32> = Vec::new();
    let mut order = Vec::new();
    let mut arrive = |node: usize, reached: &mut Vec<bool>, held: &mut Vec<u32>| {
        reached[node] = true;
        order.push(node as u32);
        held.extend(
            desc.keys
                .iter()
                .filter(|k| k.1 as usize == node)
                .map(|k| k.0),
        );
    };
    arrive(desc.start as usize, &mut reached, &mut held);
    'scan: loop {
        for e in &desc.edges {
            let (a, b) = (e.a as usize, e.b as usize);
            if reached[a] == reached[b] || (e.lock != 0 && !held.contains(&e.lock)) {
                continue;
            }
            arrive(if reached[a] { b } else { a }, &mut reached, &mut held);
            continue 'scan;
        }
        break;
    }
    order
}
