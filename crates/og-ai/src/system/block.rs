//! The `og.ai` state block: memories, blackboards and pending noises.

use super::*;
use og_core::bytes::{ByteReader, ByteWriter};

pub(super) struct AiBlock(pub(super) AiSystem);

#[derive(Debug)]
struct Saved {
    mems: IdMap<u64, AgentMem>,
    forward: IdMap<u64, Vec3>,
    seen: IdMap<u64, u64>,
    heard: IdMap<u64, u64>,
    noises: Vec<Noise>,
    origin: Vec3,
    squads: SquadBlackboard,
    threats: IdMap<u64, ThreatTable>,
}

fn put_value(w: &mut ByteWriter<'_>, v: &Value) {
    match v {
        Value::Num(n) => {
            w.u8(0);
            w.f64(*n);
        }
        Value::Bool(b) => {
            w.u8(1);
            w.bool(*b);
        }
        Value::Vec(v) => {
            w.u8(2);
            w.vec3(*v);
        }
        Value::Entity(e) => {
            w.u8(3);
            w.u64(*e);
        }
        Value::Text(s) => {
            w.u8(4);
            w.str(s);
        }
    }
}

fn read_value(r: &mut ByteReader<'_>) -> Result<Value> {
    Ok(match r.u8()? {
        0 => Value::Num(r.f64()?),
        1 => Value::Bool(r.bool()?),
        2 => Value::Vec(r.vec3()?),
        3 => Value::Entity(r.u64()?),
        4 => Value::Text(r.string()?),
        tag => {
            return Err(og_core::Error::new(
                og_core::ErrorKind::Parse,
                format!("og-ai: invalid blackboard value tag {tag}"),
            ));
        }
    })
}

impl StateBlock for AiBlock {
    fn scope(&self) -> og_core::StateScope {
        og_core::StateScope::Sim
    }

    fn save(&self, writer: &mut dyn std::io::Write) -> og_core::Result<()> {
        let mut buf = Vec::new();
        let write_into = |o: &mut Vec<u8>| {
            let st = lock(&self.0.state);
            let mut w = ByteWriter::new(o);
            w.u32(st.mems.len() as u32);
            for (k, m) in &st.mems {
                w.u64(*k);
                w.u64(m.behaviour);
                w.bool(m.started);
                w.bool(m.entered);
                w.u32(m.state);
                w.u64(m.state_since);
                w.u32(m.nodes.len() as u32);
                for n in &m.nodes {
                    w.bool(n.running);
                    w.u32(n.index);
                    w.u32(n.count);
                    w.u64(n.since);
                    w.u64(n.until);
                    w.bool(n.point.is_some());
                    if let Some(pt) = n.point {
                        w.vec3(pt);
                    }
                    w.bool(n.point_is_world);
                }
                w.u32(m.keys.len() as u32);
                for (k, v) in &m.keys {
                    w.str(k);
                    put_value(&mut w, v);
                }
                w.vec3(m.home);
                w.f32(m.base_speed);
                w.u32(m.leaf);
                w.u32(m.status);
                w.u32(m.path.len() as u32);
                for p in &m.path {
                    w.u32(*p);
                }
                w.u32(m.results.len() as u32);
                for (node, ok) in &m.results {
                    w.u32(*node);
                    w.bool(*ok);
                }
            }
            for map in [&st.seen_tick, &st.heard_tick] {
                w.u32(map.len() as u32);
                for (k, v) in map {
                    w.u64(*k);
                    w.u64(*v);
                }
            }
            w.u32(st.forward.len() as u32);
            for (k, v) in &st.forward {
                w.u64(*k);
                w.vec3(*v);
            }
            w.u32(st.noises.len() as u32);
            for n in &st.noises {
                w.vec3(n.position);
                w.f32(n.loudness);
                w.u64(n.source);
                w.u32(n.tag);
            }
            w.vec3(st.origin);
            w.u32(st.squads.squads.len() as u32);
            for (&sid, map) in &st.squads.squads {
                w.u32(sid);
                w.u32(map.len() as u32);
                for (k, v) in map {
                    w.str(k);
                    put_value(&mut w, v);
                }
            }
            w.u32(st.threats.len() as u32);
            for (agent, table) in &st.threats {
                w.u64(*agent);
                let entries = table.entries();
                w.u32(entries.len() as u32);
                for e in entries {
                    w.u64(e.entity);
                    w.f32(e.threat);
                    w.u64(e.last_tick);
                }
            }
        };
        write_into(&mut buf);
        writer
            .write_all(&buf)
            .map_err(|e| og_core::Error::new(og_core::ErrorKind::Invalid, e.to_string()))
    }

    fn decode(&self, bytes: &[u8]) -> Result<Box<dyn Any + Send>> {
        let mut r = ByteReader::new(bytes, "the og.ai state block");
        let mut mems = IdMap::new();
        for _ in 0..r.u32()? {
            let k = r.u64()?;
            let mut m = AgentMem {
                behaviour: r.u64()?,
                started: r.bool()?,
                entered: r.bool()?,
                state: r.u32()?,
                state_since: r.u64()?,
                ..AgentMem::default()
            };
            for _ in 0..r.u32()? {
                let running = r.bool()?;
                let index = r.u32()?;
                let count = r.u32()?;
                let since = r.u64()?;
                let until = r.u64()?;
                let has_point = r.bool()?;
                let point = if has_point { Some(r.vec3()?) } else { None };
                let point_is_world = r.bool()?;
                m.nodes.push(NodeMem {
                    running,
                    index,
                    count,
                    since,
                    until,
                    point,
                    point_is_world,
                });
            }
            for _ in 0..r.u32()? {
                let key = r.string()?;
                let v = read_value(&mut r)?;
                m.keys.insert(key, v);
            }
            m.home = r.vec3()?;
            m.base_speed = r.f32()?;
            m.leaf = r.u32()?;
            m.status = r.u32()?;
            for _ in 0..r.u32()? {
                m.path.push(r.u32()?);
            }
            for _ in 0..r.u32()? {
                let node = r.u32()?;
                m.results.insert(node, r.bool()?);
            }
            mems.insert(k, m);
        }
        let mut maps = [IdMap::new(), IdMap::new()];
        for map in &mut maps {
            for _ in 0..r.u32()? {
                let k = r.u64()?;
                map.insert(k, r.u64()?);
            }
        }
        let mut forward = IdMap::new();
        for _ in 0..r.u32()? {
            let k = r.u64()?;
            forward.insert(k, r.vec3()?);
        }
        let mut noises = Vec::new();
        for _ in 0..r.u32()? {
            noises.push(Noise {
                position: r.vec3()?,
                loudness: r.f32()?,
                source: r.u64()?,
                tag: r.u32()?,
            });
        }
        let origin = r.vec3()?;
        let mut squads = SquadBlackboard::default();
        for _ in 0..r.u32()? {
            let sid = r.u32()?;
            for _ in 0..r.u32()? {
                let k = r.string()?;
                let v = read_value(&mut r)?;
                squads.set(sid, k, v);
            }
        }
        let mut threats = IdMap::new();
        for _ in 0..r.u32()? {
            let agent = r.u64()?;
            let mut table = ThreatTable::default();
            for _ in 0..r.u32()? {
                let entity = r.u64()?;
                let threat = r.f32()?;
                let last_tick = r.u64()?;
                table.add_threat(entity, threat, last_tick);
            }
            if !table.is_empty() {
                threats.insert(agent, table);
            }
        }
        let [seen, heard] = maps;
        Ok(Box::new(Saved {
            mems,
            forward,
            seen,
            heard,
            noises,
            origin,
            squads,
            threats,
        }))
    }

    fn apply(&mut self, decoded: Option<Box<dyn Any + Send>>) {
        let mut st = lock(&self.0.state);
        match decoded.and_then(|d| d.downcast::<Saved>().ok()) {
            Some(s) => {
                st.mems = s.mems;
                st.forward = s.forward;
                st.seen_tick = s.seen;
                st.heard_tick = s.heard;
                st.noises = s.noises;
                st.origin = s.origin;
                st.squads = s.squads;
                st.threats = s.threats;
            }
            None => {
                st.origin = Vec3::ZERO;
                st.mems.clear();
                st.forward.clear();
                st.seen_tick.clear();
                st.heard_tick.clear();
                st.noises.clear();
                st.squads.clear();
                st.threats.clear();
            }
        }
        st.commands.clear();
    }

    /// Every agent's wander point, home and og.ai's own place keys, the
    /// noises not yet heard, and the offset the behaviours' authored
    /// points (routes, MoveTo) are read at. A key the game set is the
    /// game's value: og.OriginShifted says when to move it.
    fn shift(&mut self, s: &og_ecs::Shift) {
        let mut st = lock(&self.0.state);
        for m in st.mems.values_mut() {
            for n in &mut m.nodes {
                if n.point_is_world
                    && let Some(pt) = &mut n.point
                {
                    *pt = s.moved(*pt);
                }
            }
            m.home = s.moved(m.home);
            for k in ["position", "targetPosition", "lastSeen", "heardAt"] {
                if let Some(Value::Vec(v)) = m.keys.get_mut(k) {
                    *v = s.moved(*v);
                }
            }
        }
        for n in &mut st.noises {
            n.position = s.moved(n.position);
        }
        for squad in st.squads.squads.values_mut() {
            for val in squad.values_mut() {
                if let Value::Vec(v) = val {
                    *v = s.moved(*v);
                }
            }
        }
        st.origin = s.moved(st.origin);
    }

    /// Per agent: its `mind` (the behaviour handle it runs, the machine's
    /// state, each node's memory, home, speed, leaf and pending results),
    /// its `blackboard` (every key, an entity value as an entity) and its
    /// `perception` (the way it last moved, whether it ever saw or heard).
    /// A noise is a `noise` record on its source (one with none is in the
    /// global `noises`). A behaviour is named by what it parsed to, never
    /// its handle's number. The ticks a state and a running node started at
    /// and an agent last saw or heard at are [`Field::Tick`]s, a cooldown's
    /// or wait's end an [`Field::Until`]: compared relative to each world's
    /// clock, which a restart does not turn back.
    fn form(&self, bytes: &[u8]) -> Result<og_core::block_form::BlockForm> {
        use og_core::block_form::{BlockForm, Field, Record, Records};
        use serde_json::json;
        let s = self
            .decode(bytes)?
            .downcast::<Saved>()
            .expect("decoded by AiBlock::decode");
        let mut out = Records::default();
        let behaviours = lock(&self.0.behaviours);
        for (k, m) in &s.mems {
            let nodes: Vec<_> = m
                .nodes
                .iter()
                .map(|n| {
                    json!({ "running": n.running, "index": n.index, "count": n.count,
                            "point": n.point.map(|p| p.to_array()),
                            "pointIsWorld": n.point_is_world })
                })
                .collect();
            let mut mind = Record::new(*k, "mind");
            // Each node's clock: when it started running, and until when it waits.
            for (i, n) in m.nodes.iter().enumerate() {
                let since = if n.running { n.since } else { 0 };
                mind = mind
                    .field(&format!("node {i} since"), Field::Tick(since))
                    .field(&format!("node {i} until"), Field::Until(n.until));
            }
            let behaviour = behaviours
                .name(m.behaviour)
                .unwrap_or_else(|| format!("unknown {:#x}", m.behaviour));
            out.entities.push(
                mind.field("behaviour", Field::of(&behaviour))
                    .field("stateSince", Field::Tick(m.state_since))
                    .field("started", Field::of(&m.started))
                    .field("entered", Field::of(&m.entered))
                    .field("state", Field::of(&m.state))
                    .field("nodes", Field::of(&nodes))
                    .field("home", Field::of(&m.home.to_array()))
                    .field("baseSpeed", Field::of(&m.base_speed))
                    .field("leaf", Field::of(&m.leaf))
                    .field("status", Field::of(&m.status))
                    .field("path", Field::of(&m.path))
                    .field("results", Field::of(&m.results)),
            );
            let mut board = Record::new(*k, "blackboard");
            for (name, v) in &m.keys {
                let f = match v {
                    Value::Num(n) => Field::of(n),
                    Value::Bool(b) => Field::of(b),
                    Value::Vec(v) => Field::of(&v.to_array()),
                    Value::Entity(e) => Field::Entity(*e),
                    Value::Text(s) => Field::of(s),
                };
                board = board.field(name, f);
            }
            out.entities.push(board);
        }
        let mut sensed: Vec<u64> = s
            .forward
            .keys()
            .chain(s.seen.keys())
            .chain(s.heard.keys())
            .copied()
            .collect();
        sensed.sort_unstable();
        sensed.dedup();
        for k in sensed {
            out.entities.push(
                Record::new(k, "perception")
                    .field(
                        "forward",
                        Field::of(&s.forward.get(&k).map(|v| v.to_array())),
                    )
                    .field(
                        "lastSeen",
                        Field::Tick(s.seen.get(&k).copied().unwrap_or(0)),
                    )
                    .field(
                        "lastHeard",
                        Field::Tick(s.heard.get(&k).copied().unwrap_or(0)),
                    ),
            );
        }
        let mut unsourced = Vec::new();
        let mut index: BTreeMap<u64, u32> = BTreeMap::new();
        for n in &s.noises {
            let at = (n.position.to_array(), n.loudness);
            if n.source == 0 {
                unsourced.push(at);
                continue;
            }
            let i = index.entry(n.source).or_insert(0);
            out.entities.push(
                Record::new(n.source, "noise")
                    .key(Field::of(&*i))
                    .field("position", Field::of(&at.0))
                    .field("loudness", Field::of(&at.1)),
            );
            *i += 1;
        }
        out.global
            .push(("noises".to_owned(), Field::of(&unsourced)));
        out.global
            .push(("origin".to_owned(), Field::of(&s.origin.to_array())));
        Ok(BlockForm::Entities(out))
    }

    fn extract_entities(
        &self,
        entities: &[og_ecs::Entity],
    ) -> Result<Vec<(og_ecs::Entity, Vec<u8>)>> {
        let st = lock(&self.0.state);
        let mut out = Vec::new();
        for &e in entities {
            let k = e.to_bits();
            let mem = st.mems.get(&k);
            let fwd = st.forward.get(&k);
            let seen = st.seen_tick.get(&k);
            let heard = st.heard_tick.get(&k);
            let threat = st.threats.get(&k).filter(|t| !t.is_empty());
            if mem.is_none()
                && fwd.is_none()
                && seen.is_none()
                && heard.is_none()
                && threat.is_none()
            {
                continue;
            }
            let mut buf = Vec::new();
            let mut w = ByteWriter::new(&mut buf);
            w.bool(mem.is_some());
            if let Some(m) = mem {
                w.u64(m.behaviour);
                w.bool(m.started);
                w.bool(m.entered);
                w.u32(m.state);
                w.u64(m.state_since);
                w.u32(m.nodes.len() as u32);
                for n in &m.nodes {
                    w.bool(n.running);
                    w.u32(n.index);
                    w.u32(n.count);
                    w.u64(n.since);
                    w.u64(n.until);
                    w.bool(n.point.is_some());
                    if let Some(pt) = n.point {
                        w.vec3(pt);
                    }
                    w.bool(n.point_is_world);
                }
                w.u32(m.keys.len() as u32);
                for (key, val) in &m.keys {
                    w.str(key);
                    put_value(&mut w, val);
                }
                w.vec3(m.home);
                w.f32(m.base_speed);
                w.u32(m.leaf);
                w.u32(m.status);
                w.u32(m.path.len() as u32);
                for p in &m.path {
                    w.u32(*p);
                }
                w.u32(m.results.len() as u32);
                for (node, ok) in &m.results {
                    w.u32(*node);
                    w.bool(*ok);
                }
            }
            w.bool(fwd.is_some());
            if let Some(v) = fwd {
                w.vec3(*v);
            }
            w.bool(seen.is_some());
            if let Some(t) = seen {
                w.u64(*t);
            }
            w.bool(heard.is_some());
            if let Some(t) = heard {
                w.u64(*t);
            }
            w.bool(threat.is_some());
            if let Some(table) = threat {
                let entries = table.entries();
                w.u32(entries.len() as u32);
                for te in entries {
                    w.u64(te.entity);
                    w.f32(te.threat);
                    w.u64(te.last_tick);
                }
            }
            out.push((e, buf));
        }
        Ok(out)
    }

    fn restore_entities(&mut self, rows: &[(og_ecs::Entity, Vec<u8>)]) -> Result<()> {
        let mut st = lock(&self.0.state);
        for (e, bytes) in rows {
            let k = e.to_bits();
            let mut r = ByteReader::new(bytes, "og.ai entity state");
            if r.bool()? {
                let mut m = AgentMem {
                    behaviour: r.u64()?,
                    started: r.bool()?,
                    entered: r.bool()?,
                    state: r.u32()?,
                    state_since: r.u64()?,
                    ..AgentMem::default()
                };
                for _ in 0..r.u32()? {
                    let running = r.bool()?;
                    let index = r.u32()?;
                    let count = r.u32()?;
                    let since = r.u64()?;
                    let until = r.u64()?;
                    let has_point = r.bool()?;
                    let point = if has_point { Some(r.vec3()?) } else { None };
                    let point_is_world = r.bool()?;
                    m.nodes.push(NodeMem {
                        running,
                        index,
                        count,
                        since,
                        until,
                        point,
                        point_is_world,
                    });
                }
                for _ in 0..r.u32()? {
                    let key = r.string()?;
                    let val = read_value(&mut r)?;
                    m.keys.insert(key, val);
                }
                m.home = r.vec3()?;
                m.base_speed = r.f32()?;
                m.leaf = r.u32()?;
                m.status = r.u32()?;
                for _ in 0..r.u32()? {
                    m.path.push(r.u32()?);
                }
                for _ in 0..r.u32()? {
                    let node = r.u32()?;
                    m.results.insert(node, r.bool()?);
                }
                st.mems.insert(k, m);
            }
            if r.bool()? {
                st.forward.insert(k, r.vec3()?);
            }
            if r.bool()? {
                st.seen_tick.insert(k, r.u64()?);
            }
            if r.bool()? {
                st.heard_tick.insert(k, r.u64()?);
            }
            if r.bool()? {
                let mut table = ThreatTable::default();
                for _ in 0..r.u32()? {
                    let entity = r.u64()?;
                    let threat = r.f32()?;
                    let last_tick = r.u64()?;
                    table.add_threat(entity, threat, last_tick);
                }
                if !table.is_empty() {
                    st.threats.insert(k, table);
                }
            }
            r.finish()?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod wave6_tests {
    use super::*;

    #[test]
    fn read_value_rejects_unknown_tag() {
        let bad = [5u8, 0, 0, 0, 0, 0, 0, 0, 0];
        let mut r = ByteReader::new(&bad, "test");
        let err = read_value(&mut r).expect_err("tag 5 must return format error");
        assert!(err.to_string().contains("invalid blackboard value tag 5"));
    }

    #[test]
    fn value_text_roundtrips_binary() {
        let mut buf = Vec::new();
        {
            let mut w = ByteWriter::new(&mut buf);
            put_value(&mut w, &Value::Text("investigate_door".into()));
        }
        let mut r = ByteReader::new(&buf, "test");
        assert_eq!(
            read_value(&mut r).unwrap(),
            Value::Text("investigate_door".into())
        );
    }

    #[test]
    fn ai_block_shift_moves_squad_blackboard_vec_values() {
        let sys = AiSystem {
            behaviours: Default::default(),
            state: Arc::new(Mutex::new(State::default())),
        };
        {
            let mut st = lock(&sys.state);
            st.squads.set(
                7,
                "rally".to_owned(),
                Value::Vec(Vec3::new(100.0, 5.0, -20.0)),
            );
            st.squads.set(7, "count".to_owned(), Value::Num(3.0));
        }
        let mut block = AiBlock(sys.clone());
        let shift = og_ecs::Shift::new(og_core::math::DVec3::new(-50.0, 0.0, 20.0), Vec::new());
        block.shift(&shift);
        let st = lock(&sys.state);
        assert_eq!(
            st.squads.get(7, "rally"),
            Some(Value::Vec(Vec3::new(50.0, 5.0, 0.0)))
        );
        assert_eq!(st.squads.get(7, "count"), Some(Value::Num(3.0)));
    }
}
