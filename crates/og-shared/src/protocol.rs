//! The shared-world protocol: binary
//! messages, one per WebSocket binary frame (later one per WebTransport
//! datagram or stream frame). The first byte names the message.
//!
//! An avatar's state crosses quantized ([`AvatarState`]): its cell (whole
//! cells of `cellSize` metres on each axis), its place in the cell (u16 per
//! axis, 2 mm steps at 128 m), its velocity (i16 per axis, 1 cm/s steps)
//! and its yaw (u16), plus up to [`MAX_FIELDS`] bytes of the game's own
//! fields, packed by the engine through reflection and opaque here. A state
//! crosses as a delta: a mask of what differs from a baseline both ends
//! hold, then those parts.
//!
//! Snapshot baselines. The client acknowledges every snapshot it receives
//! (`ack_tick` and the 32 before it as bits, on every proposal). For a
//! snapshot at tick T the server names `base`, the newest acknowledged tick
//! it knows of; an avatar's baseline is its state in the newest snapshot at
//! or before `base`, no older than `base - ACK_WINDOW`, that the client
//! received, that carried it and that is not older than its `enter`. Both
//! ends know that set exactly, so the decode never guesses, also when
//! snapshots are lost (on datagrams). The server keeps only its last few
//! sent states of each avatar; an update it writes over none is marked
//! `WHOLE`. A local avatar id is never reused
//! within the window after its `leave`.
//!
//! Authority: `hello` names the most the client is built for and `welcome`
//! the authority the server runs. Under `validate` the client simulates and
//! the server checks each proposed state. Under `simulate` the server moves
//! the avatar itself from the input each proposal carries in a tagged
//! section after its state ([`Input`], tag [`SECTION_INPUT`]); the state
//! proposed is then the client's prediction, answered with a `correct` when
//! it strays from the server's. A server skips the tags it does not know.

use crate::wire::{Reader, WireError, WireResult, Writer};

/// The protocol's first four bytes in `hello`.
pub const MAGIC: [u8; 4] = *b"OGSW";
/// The most bytes of a game's own avatar fields.
pub const MAX_FIELDS: usize = 32;
/// The most bytes of one event.
pub const MAX_EVENT: usize = 1024;
/// The most bytes of a display name, a player id, a world name.
pub const MAX_NAME: usize = 128;
/// The most bytes of a token.
pub const MAX_TOKEN: usize = 8192;
/// The most bytes of one section of a proposal.
pub const MAX_SECTION: usize = 1024;
/// The most bytes of one shared object's state.
pub const MAX_OBJECT: usize = 1024;
/// The most bytes of a shared object's key.
pub const MAX_KEY: usize = 64;
/// How many snapshots back an acknowledgement reaches, and so a baseline.
pub const ACK_WINDOW: u32 = 32;
/// The largest message the server reads.
pub const MAX_MESSAGE: usize = 16 * 1024;

/// Who decides an avatar's movement.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Authority {
    /// The client simulates and proposes; the server checks and corrects.
    Validate = 0,
    /// The server simulates from the client's input; the client predicts.
    Simulate = 1,
}

/// The tag of a proposal's input section ([`Input`]).
pub const SECTION_INPUT: u8 = 1;

/// What moves an avatar a server simulates: 16 bytes, little-endian, in
/// the proposal's section [`SECTION_INPUT`].
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct Input {
    /// The velocity wanted along x and z, m/s; the server holds its length
    /// to the avatar kind's top speed.
    pub move_x: f32,
    pub move_z: f32,
    /// The yaw faced, radians.
    pub yaw: f32,
    /// The game's own buttons, a bit each; the engine gives them no meaning.
    pub buttons: u32,
}

impl Input {
    pub fn to_bytes(&self) -> [u8; 16] {
        let mut b = [0; 16];
        b[0..4].copy_from_slice(&self.move_x.to_le_bytes());
        b[4..8].copy_from_slice(&self.move_z.to_le_bytes());
        b[8..12].copy_from_slice(&self.yaw.to_le_bytes());
        b[12..16].copy_from_slice(&self.buttons.to_le_bytes());
        b
    }

    /// The input a section holds; none for another length or a number that
    /// is not finite.
    pub fn from_bytes(b: &[u8]) -> Option<Input> {
        let b: &[u8; 16] = b.try_into().ok()?;
        let f = |at: usize| f32::from_le_bytes([b[at], b[at + 1], b[at + 2], b[at + 3]]);
        let input = Input {
            move_x: f(0),
            move_z: f(4),
            yaw: f(8),
            buttons: u32::from_le_bytes([b[12], b[13], b[14], b[15]]),
        };
        (input.move_x.is_finite() && input.move_z.is_finite() && input.yaw.is_finite())
            .then_some(input)
    }
}

impl Authority {
    fn from_u8(v: u8) -> WireResult<Authority> {
        match v {
            0 => Ok(Authority::Validate),
            1 => Ok(Authority::Simulate),
            _ => Err(WireError("an unknown authority")),
        }
    }
}

/// Why a server refused a client.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Refusal {
    Unauthorized = 1,
    Full = 2,
    Version = 3,
    Shape = 4,
    Draining = 5,
    Invalid = 6,
    NotFound = 7,
}

impl Refusal {
    pub fn code(self) -> &'static str {
        match self {
            Refusal::Unauthorized => "unauthorized",
            Refusal::Full => "full",
            Refusal::Version => "version",
            Refusal::Shape => "shape",
            Refusal::Draining => "draining",
            Refusal::Invalid => "invalid",
            Refusal::NotFound => "not_found",
        }
    }

    fn from_u8(v: u8) -> WireResult<Refusal> {
        Ok(match v {
            1 => Refusal::Unauthorized,
            2 => Refusal::Full,
            3 => Refusal::Version,
            4 => Refusal::Shape,
            5 => Refusal::Draining,
            6 => Refusal::Invalid,
            7 => Refusal::NotFound,
            _ => return Err(WireError("an unknown refusal")),
        })
    }
}

/// An avatar's state as it crosses: quantized, so both ends hold exactly
/// the same values and compare them exactly.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct AvatarState {
    /// The cell, whole cells of the cell size on x, y and z.
    pub cell: [i32; 3],
    /// The place in the cell, in 1/65536 of the cell size.
    pub pos: [u16; 3],
    /// The velocity in cm/s.
    pub vel: [i16; 3],
    /// The yaw, in 1/65536 of a turn (used when `quat_packed` is `None`).
    pub yaw: u16,
    /// Optional smallest-three packed 3D unit quaternion (2-bit largest index +
    /// 3 × 10-bit components) for full 3D orientation (flight/vehicles) without
    /// consuming `MAX_FIELDS`.
    pub quat_packed: Option<u32>,
    /// The game's own fields, `fields_len` bytes of them.
    pub fields: [u8; MAX_FIELDS],
    pub fields_len: u8,
}

/// Packs a unit quaternion `[x, y, z, w]` into 32 bits using smallest-three
/// encoding (2-bit largest-component index + three 10-bit quantized components).
pub fn pack_quat(q: [f32; 4]) -> u32 {
    let len = (q[0] * q[0] + q[1] * q[1] + q[2] * q[2] + q[3] * q[3]).sqrt();
    let mut n = if len > 1e-6 {
        [q[0] / len, q[1] / len, q[2] / len, q[3] / len]
    } else {
        [0.0, 0.0, 0.0, 1.0]
    };
    let mut largest = 0usize;
    let mut max_abs = n[0].abs();
    for (i, &v) in n.iter().enumerate().skip(1) {
        if v.abs() > max_abs {
            max_abs = v.abs();
            largest = i;
        }
    }
    if n[largest] < 0.0 {
        for c in &mut n {
            *c = -*c;
        }
    }
    let mut comps = [0u32; 3];
    let mut k = 0;
    for (i, &c) in n.iter().enumerate() {
        if i == largest {
            continue;
        }
        let norm = (c * std::f32::consts::SQRT_2 * 0.5 + 0.5).clamp(0.0, 1.0);
        comps[k] = (norm * 1023.0).round() as u32;
        k += 1;
    }
    ((largest as u32) << 30) | (comps[0] << 20) | (comps[1] << 10) | comps[2]
}

/// Unpacks a 32-bit smallest-three quaternion back to a unit `[x, y, z, w]`.
pub fn unpack_quat(packed: u32) -> [f32; 4] {
    let largest = ((packed >> 30) & 3) as usize;
    let q0 = ((packed >> 20) & 0x3ff) as f32;
    let q1 = ((packed >> 10) & 0x3ff) as f32;
    let q2 = (packed & 0x3ff) as f32;
    let decode = |v: f32| ((v / 1023.0) * 2.0 - 1.0) * std::f32::consts::FRAC_1_SQRT_2;
    let vals = [decode(q0), decode(q1), decode(q2)];
    let sq = vals[0] * vals[0] + vals[1] * vals[1] + vals[2] * vals[2];
    let missing = (1.0 - sq).max(0.0).sqrt();
    let mut out = [0.0f32; 4];
    let mut k = 0;
    for (i, slot) in out.iter_mut().enumerate() {
        if i == largest {
            *slot = missing;
        } else {
            *slot = vals[k];
            k += 1;
        }
    }
    out
}

/// Where a shared object is: its cell, its place in the cell and its yaw,
/// quantized as an avatar's are.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Place {
    pub cell: [i32; 3],
    pub pos: [u16; 3],
    pub yaw: u16,
}

impl Place {
    /// A place from world units: metres (any distance) and radians.
    pub fn from_world(cell_size: f64, at: [f64; 3], yaw: f32) -> Place {
        let s = AvatarState::from_world(cell_size, at, [0.0; 3], yaw);
        Place {
            cell: s.cell,
            pos: s.pos,
            yaw: s.yaw,
        }
    }

    fn as_state(&self) -> AvatarState {
        AvatarState {
            cell: self.cell,
            pos: self.pos,
            yaw: self.yaw,
            ..AvatarState::default()
        }
    }

    pub fn position(&self, cell_size: f64) -> [f64; 3] {
        self.as_state().position(cell_size)
    }

    pub fn yaw(&self) -> f32 {
        self.as_state().yaw()
    }

    pub fn write(&self, w: &mut Writer) {
        for c in self.cell {
            w.zigzag(i64::from(c));
        }
        for p in self.pos {
            w.u16(p);
        }
        w.u16(self.yaw);
    }

    pub fn read(r: &mut Reader) -> WireResult<Place> {
        let mut cell = [0i32; 3];
        for c in &mut cell {
            *c = i32::try_from(r.zigzag()?).map_err(|_| WireError("a cell is out of range"))?;
        }
        Ok(Place {
            cell,
            pos: [r.u16()?, r.u16()?, r.u16()?],
            yaw: r.u16()?,
        })
    }
}

/// Whether a key names a shared object: 1 to 64 of letters, digits, `.`,
/// `_`, `-`, `:` and `/`.
pub fn object_key(key: &str) -> bool {
    !key.is_empty()
        && key.len() <= MAX_KEY
        && key
            .bytes()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, b'.' | b'_' | b'-' | b':' | b'/'))
}

/// A shared object as the server holds it: its key in its world, the
/// version its last change made (from 1), its place and the game's bytes.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct SharedObject {
    pub key: String,
    pub version: u32,
    pub place: Place,
    pub data: Vec<u8>,
}

impl SharedObject {
    pub fn write(&self, w: &mut Writer) {
        w.str(&self.key);
        w.varint(u64::from(self.version));
        self.place.write(w);
        w.bytes(&self.data);
    }

    pub fn read(r: &mut Reader) -> WireResult<SharedObject> {
        Ok(SharedObject {
            key: r.str(MAX_KEY)?.to_string(),
            version: r.varint_u32()?,
            place: Place::read(r)?,
            data: r.bytes(MAX_OBJECT)?.to_vec(),
        })
    }
}

/// A client's change to a shared object, which the server applies in the
/// order it arrives.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ObjectOp {
    /// This op's number, echoed in its answer (`op`).
    pub seq: u32,
    pub key: String,
    /// Apply only while the object's version is this (0: while it does
    /// not exist); `None`: whatever it is.
    pub expect: Option<u32>,
    /// The object's new place and bytes; `None` removes it.
    pub set: Option<(Place, Vec<u8>)>,
}

/// The parts of a state a delta carries.
pub mod mask {
    pub const CELL: u8 = 1;
    pub const POS: u8 = 2;
    pub const VEL: u8 = 4;
    pub const YAW: u8 = 8;
    pub const FIELDS: u8 = 16;
    /// The state parts.
    pub const STATE: u8 = CELL | POS | VEL | YAW | FIELDS;
    /// An update: written over no baseline (every part absolute), as when
    /// the server holds none of the states the client acknowledged.
    pub const WHOLE: u8 = 32;
    /// A proposal: tagged sections follow the state.
    pub const SECTIONS: u8 = 64;
    /// A proposal: a teleport. An update: the avatar jumped (do not
    /// interpolate across it).
    pub const JUMP: u8 = 128;
}

impl AvatarState {
    /// A state from world units: position in metres (f64, any distance),
    /// velocity in m/s, yaw in radians.
    pub fn from_world(
        cell_size: f64,
        position: [f64; 3],
        velocity: [f32; 3],
        yaw: f32,
    ) -> AvatarState {
        let mut s = AvatarState::default();
        for a in 0..3 {
            let c = (position[a] / cell_size).floor();
            let mut q = ((position[a] / cell_size - c) * 65536.0).round();
            let mut c = c as i64;
            if q >= 65536.0 {
                q = 0.0;
                c += 1;
            }
            s.cell[a] = c.clamp(i64::from(i32::MIN), i64::from(i32::MAX)) as i32;
            s.pos[a] = q as u16;
            s.vel[a] = (velocity[a] * 100.0).round().clamp(-32768.0, 32767.0) as i16;
        }
        let turn = (yaw / std::f32::consts::TAU).rem_euclid(1.0);
        s.yaw = ((turn * 65536.0).round() as u32 & 0xffff) as u16;
        s
    }

    /// The position in metres.
    pub fn position(&self, cell_size: f64) -> [f64; 3] {
        std::array::from_fn(|a| {
            (f64::from(self.cell[a]) + f64::from(self.pos[a]) / 65536.0) * cell_size
        })
    }

    /// The velocity in m/s.
    pub fn velocity(&self) -> [f32; 3] {
        std::array::from_fn(|a| f32::from(self.vel[a]) / 100.0)
    }

    /// The yaw in radians, 0 to 2π.
    pub fn yaw(&self) -> f32 {
        f32::from(self.yaw) / 65536.0 * std::f32::consts::TAU
    }

    /// Full 3D unit quaternion `[x, y, z, w]` (from `quat_packed` if present,
    /// otherwise derived from `yaw` around +Y).
    pub fn orientation(&self) -> [f32; 4] {
        match self.quat_packed {
            Some(p) => unpack_quat(p),
            None => {
                let half = self.yaw() * 0.5;
                [0.0, og_core::math::sin(half), 0.0, og_core::math::cos(half)]
            }
        }
    }

    /// Stores a full 3D unit quaternion `[x, y, z, w]` in compact 32-bit form.
    pub fn set_orientation(&mut self, q: [f32; 4]) {
        self.quat_packed = Some(pack_quat(q));
    }

    pub fn fields(&self) -> &[u8] {
        &self.fields[..usize::from(self.fields_len)]
    }

    pub fn set_fields(&mut self, b: &[u8]) {
        let n = b.len().min(MAX_FIELDS);
        self.fields = [0; MAX_FIELDS];
        self.fields[..n].copy_from_slice(&b[..n]);
        self.fields_len = n as u8;
    }

    /// The parts that differ from `base` (every part without one).
    pub fn diff(&self, base: Option<&AvatarState>) -> u8 {
        let Some(b) = base else {
            return mask::STATE;
        };
        let mut m = 0;
        if self.cell != b.cell {
            m |= mask::CELL;
        }
        if self.pos != b.pos {
            m |= mask::POS;
        }
        if self.vel != b.vel {
            m |= mask::VEL;
        }
        if self.yaw != b.yaw || self.quat_packed != b.quat_packed {
            m |= mask::YAW;
        }
        if self.fields() != b.fields() {
            m |= mask::FIELDS;
        }
        m
    }

    /// Write the parts in `m` (its state bits; the mask itself is the caller's).
    pub fn write_parts(&self, m: u8, base: Option<&AvatarState>, w: &mut Writer) {
        if m & mask::CELL != 0 {
            let b = base.map_or([0; 3], |b| b.cell);
            for a in 0..3 {
                w.zigzag(i64::from(self.cell[a]) - i64::from(b[a]));
            }
        }
        if m & mask::POS != 0 {
            for p in self.pos {
                w.u16(p);
            }
        }
        if m & mask::VEL != 0 {
            for v in self.vel {
                w.i16(v);
            }
        }
        if m & mask::YAW != 0 {
            match self.quat_packed {
                Some(q) => {
                    w.u8(1);
                    w.u32(q);
                }
                None => {
                    w.u8(0);
                    w.u16(self.yaw);
                }
            }
        }
        if m & mask::FIELDS != 0 {
            w.bytes(self.fields());
        }
    }

    /// Read the parts in `m` over `base` (the zero state without one).
    pub fn read_parts(
        m: u8,
        base: Option<&AvatarState>,
        r: &mut Reader,
    ) -> WireResult<AvatarState> {
        let mut s = base.copied().unwrap_or_default();
        if base.is_none() && m & mask::STATE != mask::STATE {
            return Err(WireError("a state without a baseline is not whole"));
        }
        if m & mask::CELL != 0 {
            for c in &mut s.cell {
                let v = i64::from(*c) + r.zigzag()?;
                *c = i32::try_from(v).map_err(|_| WireError("a cell is out of range"))?;
            }
        }
        if m & mask::POS != 0 {
            for p in &mut s.pos {
                *p = r.u16()?;
            }
        }
        if m & mask::VEL != 0 {
            for v in &mut s.vel {
                *v = r.i16()?;
            }
        }
        if m & mask::YAW != 0 {
            match r.u8()? {
                0 => {
                    s.yaw = r.u16()?;
                    s.quat_packed = None;
                }
                1 => {
                    s.quat_packed = Some(r.u32()?);
                }
                _ => return Err(WireError("an unknown orientation mode")),
            }
        }
        if m & mask::FIELDS != 0 {
            let f = r.bytes(MAX_FIELDS)?;
            s.set_fields(f);
        }
        Ok(s)
    }
}

/// A client's first message.
#[derive(Clone, Debug, PartialEq)]
pub struct Hello {
    pub engine_build: String,
    /// The provider's token, opaque to the engine.
    pub token: String,
    /// The world to join.
    pub world: String,
    /// The fingerprint of the game's avatar shape (its fields' layout).
    pub shape: u64,
    /// The bytes of the game's fields every state carries.
    pub fields_len: u8,
    /// The most authority the client is built for: one built for
    /// `simulate` also proposes to a server that validates.
    pub authority: Authority,
    /// The proposals a second the client sends.
    pub send_hz: u8,
    /// The avatar kind (its movement rules), when the token names none.
    pub kind: u32,
    /// The session to resume after a lost connection.
    pub resume: Option<u64>,
}

/// One proposal of the client's own avatar.
#[derive(Clone, Debug, PartialEq)]
pub struct Propose {
    /// This proposal's number, from 1.
    pub seq: u32,
    /// The proposal its state is a delta over (0: none, the state is whole).
    pub base: u32,
    /// The newest snapshot tick received, and the 32 before it as bits
    /// (bit i: tick `ack_tick - 1 - i`).
    pub ack_tick: u32,
    pub ack_bits: u32,
    pub teleport: bool,
    pub state: AvatarState,
    /// Tagged sections: [`SECTION_INPUT`] for a server that simulates.
    pub sections: Vec<(u8, Vec<u8>)>,
}

/// A message from a client.
#[derive(Clone, Debug, PartialEq)]
pub enum ClientMsg {
    Hello(Hello),
    Propose(Propose),
    Event { channel: u8, data: Vec<u8> },
    Ping { time: u32 },
    Leave,
    Object(ObjectOp),
}

const C_HELLO: u8 = 1;
pub const C_PROPOSE: u8 = 2;
const C_EVENT: u8 = 3;
const C_PING: u8 = 4;
const C_LEAVE: u8 = 5;
const C_OBJECT: u8 = 6;

impl ClientMsg {
    /// Encode a proposal over `base` (the proposal numbered `p.base`).
    pub fn encode_propose(p: &Propose, base: Option<&AvatarState>, w: &mut Writer) {
        w.u8(C_PROPOSE);
        w.varint(u64::from(p.seq));
        w.varint(u64::from(if p.base == 0 {
            0
        } else {
            p.seq.wrapping_sub(p.base)
        }));
        w.varint(u64::from(p.ack_tick));
        w.u32(p.ack_bits);
        let base = if p.base == 0 { None } else { base };
        let mut m = p.state.diff(base);
        if !p.sections.is_empty() {
            m |= mask::SECTIONS;
        }
        if p.teleport {
            m |= mask::JUMP;
        }
        w.u8(m);
        p.state.write_parts(m, base, w);
        if !p.sections.is_empty() {
            w.varint(p.sections.len() as u64);
            for (tag, b) in &p.sections {
                w.u8(*tag);
                w.bytes(b);
            }
        }
    }

    pub fn encode(&self, w: &mut Writer) {
        match self {
            ClientMsg::Hello(h) => {
                w.u8(C_HELLO);
                w.buf.extend_from_slice(&MAGIC);
                w.str(&h.engine_build);
                w.str(&h.token);
                w.str(&h.world);
                w.u64(h.shape);
                w.u8(h.fields_len);
                w.u8(h.authority as u8);
                w.u8(h.send_hz);
                w.varint(u64::from(h.kind));
                match h.resume {
                    Some(s) => {
                        w.u8(1);
                        w.u64(s);
                    }
                    None => w.u8(0),
                }
            }
            ClientMsg::Propose(p) => ClientMsg::encode_propose(p, None, w),
            ClientMsg::Event { channel, data } => {
                w.u8(C_EVENT);
                w.u8(*channel);
                w.bytes(data);
            }
            ClientMsg::Ping { time } => {
                w.u8(C_PING);
                w.u32(*time);
            }
            ClientMsg::Leave => w.u8(C_LEAVE),
            ClientMsg::Object(op) => {
                w.u8(C_OBJECT);
                w.varint(u64::from(op.seq));
                w.str(&op.key);
                w.varint(op.expect.map_or(0, |v| u64::from(v) + 1));
                match &op.set {
                    Some((place, data)) => {
                        w.u8(1);
                        place.write(w);
                        w.bytes(data);
                    }
                    None => w.u8(0),
                }
            }
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.encode(&mut w);
        w.buf
    }

    /// Decode a message; a proposal's state is resolved through `base`,
    /// which maps a proposal number to the state it carried.
    pub fn decode(b: &[u8], base: impl Fn(u32) -> Option<AvatarState>) -> WireResult<ClientMsg> {
        let mut r = Reader::new(b);
        let msg = match r.u8()? {
            C_HELLO => {
                let magic: [u8; 4] = [r.u8()?, r.u8()?, r.u8()?, r.u8()?];
                if magic != MAGIC {
                    return Err(WireError("not a shared-world hello"));
                }
                let engine_build = r.str(64)?.to_string();
                if engine_build != og_core::build_identity::sim_abi() {
                    return Err(WireError(
                        "shared-world peers use different simulation ABIs",
                    ));
                }
                ClientMsg::Hello(Hello {
                    engine_build,
                    token: r.str(MAX_TOKEN)?.to_string(),
                    world: r.str(MAX_NAME)?.to_string(),
                    shape: r.u64()?,
                    fields_len: r.u8()?,
                    authority: Authority::from_u8(r.u8()?)?,
                    send_hz: r.u8()?,
                    kind: r.varint_u32()?,
                    resume: match r.u8()? {
                        0 => None,
                        _ => Some(r.u64()?),
                    },
                })
            }
            C_PROPOSE => {
                let seq = r.varint_u32()?;
                let back = r.varint_u32()?;
                let base_seq = if back == 0 { 0 } else { seq.wrapping_sub(back) };
                let ack_tick = r.varint_u32()?;
                let ack_bits = r.u32()?;
                let m = r.u8()?;
                let base_state = if base_seq == 0 {
                    None
                } else {
                    Some(base(base_seq).ok_or(WireError("a proposal's baseline is unknown"))?)
                };
                let state = AvatarState::read_parts(m, base_state.as_ref(), &mut r)?;
                let mut sections = Vec::new();
                if m & mask::SECTIONS != 0 {
                    let n = r.varint()?;
                    if n > 16 {
                        return Err(WireError("too many sections"));
                    }
                    for _ in 0..n {
                        let tag = r.u8()?;
                        sections.push((tag, r.bytes(MAX_SECTION)?.to_vec()));
                    }
                }
                ClientMsg::Propose(Propose {
                    seq,
                    base: base_seq,
                    ack_tick,
                    ack_bits,
                    teleport: m & mask::JUMP != 0,
                    state,
                    sections,
                })
            }
            C_EVENT => ClientMsg::Event {
                channel: r.u8()?,
                data: r.bytes(MAX_EVENT)?.to_vec(),
            },
            C_PING => ClientMsg::Ping { time: r.u32()? },
            C_LEAVE => ClientMsg::Leave,
            C_OBJECT => ClientMsg::Object(ObjectOp {
                seq: r.varint_u32()?,
                key: r.str(MAX_KEY)?.to_string(),
                expect: match r.varint()? {
                    0 => None,
                    v => Some(
                        u32::try_from(v - 1).map_err(|_| WireError("a version past 32 bits"))?,
                    ),
                },
                set: match r.u8()? {
                    0 => None,
                    1 => Some((Place::read(&mut r)?, r.bytes(MAX_OBJECT)?.to_vec())),
                    _ => return Err(WireError("an object op is a set or a remove")),
                },
            }),
            _ => return Err(WireError("an unknown client message")),
        };
        if !r.done() {
            return Err(WireError("bytes after the message"));
        }
        Ok(msg)
    }
}

/// What the server says when it takes a client in.
#[derive(Clone, Debug, PartialEq)]
pub struct Welcome {
    pub session: u64,
    /// The player's opaque id (the token's subject).
    pub player: String,
    pub name: String,
    pub tick: u32,
    pub tick_hz: u8,
    pub cell_size: f32,
    pub max_visible: u16,
    pub max_event: u16,
    pub authority: Authority,
    /// Whether this resumed an earlier session's avatar.
    pub resumed: bool,
}

/// An avatar coming into a client's set: whole, with who it is.
#[derive(Clone, Debug, PartialEq)]
pub struct Enter {
    pub id: u16,
    pub tick: u32,
    pub player: String,
    pub name: String,
    pub kind: u32,
    pub state: AvatarState,
}

/// One avatar in a snapshot, decoded.
#[derive(Clone, Debug, PartialEq)]
pub struct Update {
    pub id: u16,
    pub jump: bool,
    pub state: AvatarState,
}

/// A message from the server; snapshots are decoded by [`crate::view::View`].
#[derive(Clone, Debug, PartialEq)]
pub enum ServerMsg {
    Welcome(Welcome),
    Refused {
        code: Refusal,
        message: String,
    },
    Enter(Enter),
    Leave {
        id: u16,
    },
    Correct {
        seq: u32,
        state: AvatarState,
    },
    Event {
        from: u16,
        channel: u8,
        data: Vec<u8>,
    },
    Moving {
        reason: String,
    },
    Pong {
        time: u32,
        tick: u32,
    },
    /// A snapshot's bytes, for the view to decode against its baselines.
    Snapshot(Vec<u8>),
    /// A shared object near this client, whole: it came into sight or changed.
    Object(SharedObject),
    /// A shared object this client held left its sight or was removed.
    ObjectGone {
        key: String,
    },
    /// The answer to this client's op `seq`: taken (the object's version
    /// is now `version`; 0 when removed) or refused (`version` is the one
    /// it has, 0 for none).
    Op {
        seq: u32,
        taken: bool,
        version: u32,
    },
}

pub const S_WELCOME: u8 = 1;
pub const S_REFUSED: u8 = 2;
pub const S_SNAPSHOT: u8 = 3;
pub const S_ENTER: u8 = 4;
pub const S_LEAVE: u8 = 5;
pub const S_CORRECT: u8 = 6;
pub const S_EVENT: u8 = 7;
pub const S_MOVING: u8 = 8;
pub const S_PONG: u8 = 9;
pub const S_OBJECT: u8 = 10;
pub const S_OBJECT_GONE: u8 = 11;
pub const S_OP: u8 = 12;

/// Whether a client's message crosses WebTransport as a datagram (may be
/// lost or reordered): a proposal. Every other one goes on the stream.
pub fn client_datagram(bytes: &[u8]) -> bool {
    bytes.first() == Some(&C_PROPOSE)
}

/// Whether a server's message crosses WebTransport as a datagram: a snapshot.
pub fn server_datagram(bytes: &[u8]) -> bool {
    bytes.first() == Some(&S_SNAPSHOT)
}

impl ServerMsg {
    pub fn encode(&self, w: &mut Writer) {
        match self {
            ServerMsg::Welcome(v) => {
                w.u8(S_WELCOME);
                w.str(og_core::build_identity::sim_abi());
                w.u64(v.session);
                w.str(&v.player);
                w.str(&v.name);
                w.varint(u64::from(v.tick));
                w.u8(v.tick_hz);
                w.f32(v.cell_size);
                w.u16(v.max_visible);
                w.u16(v.max_event);
                w.u8(v.authority as u8);
                w.u8(u8::from(v.resumed));
            }
            ServerMsg::Refused { code, message } => {
                w.u8(S_REFUSED);
                w.u8(*code as u8);
                w.str(message);
            }
            ServerMsg::Enter(e) => {
                w.u8(S_ENTER);
                w.varint(u64::from(e.id));
                w.varint(u64::from(e.tick));
                w.str(&e.player);
                w.str(&e.name);
                w.varint(u64::from(e.kind));
                e.state.write_parts(mask::STATE, None, w);
            }
            ServerMsg::Leave { id } => {
                w.u8(S_LEAVE);
                w.varint(u64::from(*id));
            }
            ServerMsg::Correct { seq, state } => {
                w.u8(S_CORRECT);
                w.varint(u64::from(*seq));
                state.write_parts(mask::STATE, None, w);
            }
            ServerMsg::Event {
                from,
                channel,
                data,
            } => {
                w.u8(S_EVENT);
                w.varint(u64::from(*from));
                w.u8(*channel);
                w.bytes(data);
            }
            ServerMsg::Moving { reason } => {
                w.u8(S_MOVING);
                w.str(reason);
            }
            ServerMsg::Pong { time, tick } => {
                w.u8(S_PONG);
                w.u32(*time);
                w.varint(u64::from(*tick));
            }
            ServerMsg::Snapshot(b) => w.buf.extend_from_slice(b),
            ServerMsg::Object(o) => {
                w.u8(S_OBJECT);
                o.write(w);
            }
            ServerMsg::ObjectGone { key } => {
                w.u8(S_OBJECT_GONE);
                w.str(key);
            }
            ServerMsg::Op {
                seq,
                taken,
                version,
            } => {
                w.u8(S_OP);
                w.varint(u64::from(*seq));
                w.u8(u8::from(*taken));
                w.varint(u64::from(*version));
            }
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut w = Writer::new();
        self.encode(&mut w);
        w.buf
    }

    pub fn decode(b: &[u8]) -> WireResult<ServerMsg> {
        let mut r = Reader::new(b);
        let msg = match r.u8()? {
            S_WELCOME => {
                if r.str(64)? != og_core::build_identity::sim_abi() {
                    return Err(WireError(
                        "shared-world peers use different simulation ABIs",
                    ));
                }
                ServerMsg::Welcome(Welcome {
                    session: r.u64()?,
                    player: r.str(MAX_NAME)?.to_string(),
                    name: r.str(MAX_NAME)?.to_string(),
                    tick: r.varint_u32()?,
                    tick_hz: r.u8()?,
                    cell_size: r.f32()?,
                    max_visible: r.u16()?,
                    max_event: r.u16()?,
                    authority: Authority::from_u8(r.u8()?)?,
                    resumed: r.u8()? != 0,
                })
            }
            S_REFUSED => ServerMsg::Refused {
                code: Refusal::from_u8(r.u8()?)?,
                message: r.str(1024)?.to_string(),
            },
            S_SNAPSHOT => return Ok(ServerMsg::Snapshot(b.to_vec())),
            S_ENTER => ServerMsg::Enter(Enter {
                id: id(r.varint()?)?,
                tick: r.varint_u32()?,
                player: r.str(MAX_NAME)?.to_string(),
                name: r.str(MAX_NAME)?.to_string(),
                kind: r.varint_u32()?,
                state: AvatarState::read_parts(mask::STATE, None, &mut r)?,
            }),
            S_LEAVE => ServerMsg::Leave {
                id: id(r.varint()?)?,
            },
            S_CORRECT => ServerMsg::Correct {
                seq: r.varint_u32()?,
                state: AvatarState::read_parts(mask::STATE, None, &mut r)?,
            },
            S_EVENT => ServerMsg::Event {
                from: id(r.varint()?)?,
                channel: r.u8()?,
                data: r.bytes(MAX_EVENT)?.to_vec(),
            },
            S_MOVING => ServerMsg::Moving {
                reason: r.str(1024)?.to_string(),
            },
            S_PONG => ServerMsg::Pong {
                time: r.u32()?,
                tick: r.varint_u32()?,
            },
            S_OBJECT => ServerMsg::Object(SharedObject::read(&mut r)?),
            S_OBJECT_GONE => ServerMsg::ObjectGone {
                key: r.str(MAX_KEY)?.to_string(),
            },
            S_OP => ServerMsg::Op {
                seq: r.varint_u32()?,
                taken: r.u8()? != 0,
                version: r.varint_u32()?,
            },
            _ => return Err(WireError("an unknown server message")),
        };
        if !r.done() {
            return Err(WireError("bytes after the message"));
        }
        Ok(msg)
    }
}

fn id(v: u64) -> WireResult<u16> {
    u16::try_from(v).map_err(|_| WireError("an avatar id past 16 bits"))
}

/// A snapshot's header: what precedes its updates.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct SnapshotHead {
    pub tick: u32,
    /// The acknowledged tick the baselines come from; `None`: every update is whole.
    pub base: Option<u32>,
    /// The newest proposal the server has.
    pub ack_seq: u32,
    /// Avatars in the interest area not in this client's set.
    pub others: u32,
}

impl SnapshotHead {
    pub fn write(&self, count: usize, w: &mut Writer) {
        w.u8(S_SNAPSHOT);
        w.varint(u64::from(self.tick));
        w.varint(u64::from(self.base.map_or(0, |b| self.tick - b)));
        w.varint(u64::from(self.ack_seq));
        w.varint(u64::from(self.others));
        w.varint(count as u64);
    }

    /// The header and the count of updates after it.
    pub fn read(r: &mut Reader) -> WireResult<(SnapshotHead, usize)> {
        if r.u8()? != S_SNAPSHOT {
            return Err(WireError("not a snapshot"));
        }
        let tick = r.varint_u32()?;
        let back = r.varint_u32()?;
        let base = match back {
            0 => None,
            b if b <= ACK_WINDOW && b <= tick => Some(tick - b),
            _ => return Err(WireError("a snapshot's base is outside the window")),
        };
        let head = SnapshotHead {
            tick,
            base,
            ack_seq: r.varint_u32()?,
            others: r.varint_u32()?,
        };
        let count = r.varint()?;
        if count > 4096 {
            return Err(WireError("too many updates"));
        }
        Ok((head, count as usize))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn quat_smallest_three_pack_unpack_accuracy_and_delta_roundtrip() {
        let samples = [
            [0.0, 0.0, 0.0, 1.0],
            [0.5, 0.5, 0.5, 0.5],
            [-0.2706, 0.6533, 0.2706, 0.6533],
            [0.0, 1.0, 0.0, 0.0],
        ];
        for q in samples {
            let p = pack_quat(q);
            let u = unpack_quat(p);
            let dot = (q[0] * u[0] + q[1] * u[1] + q[2] * u[2] + q[3] * u[3]).abs();
            assert!(dot > 0.9999, "quat roundtrip dot={dot} for {q:?} -> {u:?}");
        }

        let base = AvatarState::from_world(128.0, [1.0, 2.0, 3.0], [0.0; 3], 0.5);
        let mut next = base;
        next.set_orientation([0.5, 0.5, 0.5, 0.5]);
        let m = next.diff(Some(&base));
        assert_eq!(m, mask::YAW);
        let mut w = Writer::new();
        next.write_parts(m, Some(&base), &mut w);
        let mut r = Reader::new(&w.buf);
        let decoded = AvatarState::read_parts(m, Some(&base), &mut r).unwrap();
        assert_eq!(decoded, next);
    }

    #[test]
    fn shared_object_accepts_1024_byte_payload_and_preserves_max_message() {
        assert_eq!(MAX_MESSAGE, 16 * 1024);
        assert_eq!(MAX_OBJECT, 1024);
        let obj = SharedObject {
            key: "chest/1".into(),
            version: 3,
            place: Place::from_world(128.0, [10.0, 0.0, 20.0], 1.0),
            data: vec![0x5a; MAX_OBJECT],
        };
        let wire = ServerMsg::Object(obj.clone()).to_bytes();
        assert_eq!(ServerMsg::decode(&wire).unwrap(), ServerMsg::Object(obj));
    }
}
