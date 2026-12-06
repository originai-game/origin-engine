//! Room and shared-world host transport, carried as OGWire on every engine ABI.
#![og::module(hosttransport, visibility = internal)]

/// What carries rooms here, and the room named by a Play link.
pub struct RoomHostInfo {
    /// Provider name, or `none`.
    pub host: String,
    /// Room to join once; empty without a Play link.
    pub join: String,
}

/// A room's creation request.
pub struct RoomHostCreate {
    /// Requested room name; empty lets the provider choose.
    pub name: String,
    /// Maximum peers.
    pub capacity: u32,
}

/// A room's join request.
pub struct RoomHostJoin {
    /// Room id.
    pub room: String,
    /// Player name; empty for none.
    pub name: String,
}

/// A matchmaking request.
pub struct RoomHostQuick {
    /// Matchmaking pool.
    pub mode: String,
    /// Number of peers to match.
    pub players: u32,
    /// Timeout in milliseconds; zero waits indefinitely.
    pub timeoutMs: u32,
    /// Player name.
    pub name: String,
}

/// A message sent through a room provider.
pub struct RoomHostSend {
    /// Destination peer; absent broadcasts.
    #[og::optional]
    pub to: u32,
    /// Engine channel; absent for game messages.
    #[og::optional]
    pub channel: String,
    /// Structured message when bytes is absent.
    pub data: WireValue,
    /// Binary message; absent for structured data.
    #[og::optional]
    pub bytes: Uint8Array,
    /// The provider may drop or reorder this message.
    pub unreliable: bool,
}

/// An ordered room operation from the engine to its provider.
#[og::union(tag = "op")]
pub enum RoomHostOp {
    /// Create a room.
    create(RoomHostCreate),
    /// Join a room.
    join(RoomHostJoin),
    /// Find peers in a matchmaking pool.
    quick(RoomHostQuick),
    /// Leave the room.
    leave,
    /// Send a message.
    send(RoomHostSend),
}

/// A peer named by a room provider.
pub struct RoomHostPeer {
    /// Provider-assigned peer number.
    pub peer: u32,
    /// Player name.
    pub name: String,
}

/// A successful room join.
pub struct RoomHostJoined {
    /// Room id.
    pub room: String,
    /// This client's peer number.
    pub peer: u32,
    /// Peers already present, including this client.
    pub peers: List<RoomHostPeer>,
}

/// Another peer joined, possibly returning after a lost connection.
pub struct RoomHostPeerJoined {
    /// New peer number.
    pub peer: u32,
    /// Player name.
    pub name: String,
    /// Previous peer number, when the provider verified a returning peer.
    #[og::optional]
    pub was: u32,
}

/// A peer left the room.
pub struct RoomHostPeerLeft {
    /// Departed peer number.
    pub peer: u32,
}

/// A message received from a room provider.
pub struct RoomHostMessage {
    /// Sender's peer number.
    pub from: u32,
    /// Engine channel; absent for game messages.
    #[og::optional]
    pub channel: String,
    /// Structured message when bytes is absent.
    pub data: WireValue,
    /// Binary message; absent for structured data.
    #[og::optional]
    pub bytes: Uint8Array,
}

/// The room connection ended.
pub struct RoomHostLeft {
    /// Departure reason.
    pub reason: String,
}

/// A room operation was refused.
pub struct RoomHostError {
    /// Operation being answered.
    pub op: String,
    /// Machine-readable refusal.
    pub code: String,
    /// Human-readable reason.
    pub message: String,
}

/// An ordered room event from its provider to the engine.
#[og::union(tag = "type")]
pub enum RoomHostEvent {
    /// This client joined.
    joined(RoomHostJoined),
    /// Another peer joined.
    peer_joined(RoomHostPeerJoined),
    /// A peer departed.
    peer_left(RoomHostPeerLeft),
    /// A peer sent a message.
    message(RoomHostMessage),
    /// This client left.
    left(RoomHostLeft),
    /// An operation was refused.
    error(RoomHostError),
}

/// Ask the shared-world session provider for a connection.
pub struct SharedHostConnect {
    /// World id.
    pub world: String,
    /// Reconnecting after a lost connection.
    pub reconnect: bool,
}

/// One binary shared-world protocol message.
pub struct SharedHostMessage {
    /// Raw protocol bytes, never base64 on the ABI.
    pub bytes: Uint8Array,
}

/// An ordered shared-world operation for its host.
#[og::union(tag = "op")]
pub enum SharedHostOp {
    /// Open a new connection through the session provider.
    connect(SharedHostConnect),
    /// Send a protocol message on the open connection.
    send(SharedHostMessage),
    /// Close the connection without reporting a loss.
    close,
}

/// What carries shared-world sessions here.
pub struct SharedHostInfo {
    /// Provider name, or `none`.
    pub host: String,
}

/// An opened shared-world connection.
pub struct SharedHostOpen {
    /// Transport name (`ws` or `wt`).
    pub transport: String,
    /// Provider credential, sent unchanged and never journaled.
    pub token: String,
}

/// A shared-world connection was lost.
pub struct SharedHostClosed {
    /// Human-readable reason.
    pub reason: String,
}

/// A session provider refused a connection.
pub struct SharedHostRefused {
    /// Machine-readable refusal.
    pub code: String,
    /// Human-readable reason.
    pub message: String,
}

/// Shared-world host input, applied next tick and journaled without credentials.
#[og::union(tag = "type")]
pub enum SharedHostEvent {
    /// Name the session provider.
    host(SharedHostInfo),
    /// A connection opened.
    open(SharedHostOpen),
    /// A protocol message arrived.
    message(SharedHostMessage),
    /// A connection was lost.
    closed(SharedHostClosed),
    /// The session provider refused a connection.
    refused(SharedHostRefused),
}
