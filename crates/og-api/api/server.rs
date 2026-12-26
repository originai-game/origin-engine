//! Authoritative game server RPC and notices: queries, transactional mutations, external actions and server pushes. Calls return a request number immediately and their answers arrive at the start of a later tick (og.ServerAnswered, og.server.result) so simulation remains deterministic and replayable through og.platform.journal. Game code names methods and payloads, never URLs or credentials.
//!
//! The server itself is the module project.ts names in `server.entry`. `defineContract` (`@origingame/engine/schema`) says what may be asked and `defineServer` (`@origingame/engine/server`) answers it; secrets come from the server's environment:
//!
//! ```ts
//! // server/contract.ts
//! export default defineContract({ actions: { greet: action({ input: { name: s.str({ max: 40 }) }, output: { text: s.str({ max: 200 }) } }) } });
//! // server/main.ts
//! export default defineServer({ contract, actions: { greet: async (_ctx, { name }) => ({ text: `Hello, ${name}` }) } });
//! ```
#![og::module(
    server,
    core(query, mutate, result, ServerResult, ServerAnswered)
)]

/// Server call kind: read-only query, transactional mutation or external action.
pub enum ServerCallKind {
    /// Read-only database query.
    query,
    /// Atomic transactional database mutation.
    mutation,
    /// External I/O action that may run queries and mutations.
    action,
}

/// Why a server call failed.
pub struct ServerError {
    /// Stable error code: offline, timeout, invalid, unauthorized, not_found, conflict, too_large, rate_limited, unavailable or failed.
    pub code: String,
    /// Human-readable error message.
    pub message: String,
    /// Whether the same call may succeed if retried later.
    pub retryable: bool,
}

/// Host attachment carried by og_server_set_host as OGWire.
pub struct ServerHostInfo {
    /// The server transport name (`http`, `memory`, or `none`).
    #[og::default("none")]
    pub host: String,
    /// Whether the server transport is currently connected.
    pub connected: bool,
    /// Authenticated opaque player id assigned by the server, or empty.
    pub player: String,
    /// Display name assigned by the server, or empty.
    pub name: String,
}

/// One queued server call carried by og_server_take as OGWire.
pub struct ServerHostCall {
    /// The call's request number.
    pub request: u32,
    /// `query`, `mutation` or `action`.
    pub kind: ServerCallKind,
    /// The contract method name.
    pub method: String,
    /// The method arguments as a WireValue.
    pub args: WireValue,
    /// Deterministic idempotency key for safe mutation retries.
    pub idempotencyKey: String,
    /// The tick that made the request.
    pub tick: f64,
}

/// A server host's refusal; omitted retryability follows the error code.
pub struct ServerHostError {
    /// Stable error code.
    #[og::default("failed")]
    pub code: String,
    /// Human-readable error message.
    pub message: String,
    /// Whether retrying may succeed; omitted follows the error code.
    #[og::optional]
    pub retryable: bool,
}

/// A server host's answer carried by og_server_answer as OGWire.
pub struct ServerHostAnswer {
    /// Whether the call succeeded; an absent discriminator is refused.
    #[og::optional]
    pub ok: bool,
    /// The method result on success.
    pub data: WireValue,
    /// The error on failure.
    #[og::optional]
    pub error: ServerHostError,
    /// The server's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
}

/// A server-pushed notice carried by og_server_notify as OGWire.
pub struct ServerHostNotice {
    /// The contract notice name.
    pub name: String,
    /// The notice payload.
    pub data: WireValue,
    /// The server's UTC clock in milliseconds, when known.
    #[og::optional]
    pub time: f64,
}

/// A server answer arrived at the start of this tick; read it with og.server.result.
#[og::event]
pub struct ServerAnswered {
    /// The call's request number.
    pub request: u32,
    /// Whether the call succeeded.
    pub ok: bool,
}

/// A server-pushed notice arrived at the start of this tick; read it with og.server.notice.
#[og::event]
pub struct ServerNotice {
    /// The notice's sequence number, for og.server.notice.
    pub notice: u32,
}

/// The answer to one server call.
pub struct ServerResult {
    /// The call's request number.
    pub request: u32,
    /// The contract method name.
    pub method: String,
    /// `query`, `mutation` or `action`.
    pub kind: String,
    /// Whether the call succeeded.
    pub ok: bool,
    /// The returned data on success; null on failure.
    pub data: WireValue,
    /// Why it failed.
    #[og::optional]
    pub error: ServerError,
    /// The tick the answer was applied at.
    pub tick: u32,
    /// The server's UTC clock in milliseconds when it answered, or 0.
    #[og::unit(ms)]
    pub timeMs: f64,
}

/// A notice announced by og.ServerNotice.
pub struct ServerNoticeData {
    /// Its sequence number.
    pub notice: u32,
    /// The contract notice name.
    pub name: String,
    /// The notice payload.
    pub data: WireValue,
    /// The tick it was applied at.
    pub tick: u32,
    /// The server's UTC clock in milliseconds, or 0.
    #[og::unit(ms)]
    pub timeMs: f64,
}

/// Status of the attached game server host.
pub struct ServerInfo {
    /// The host name (`http`, `memory`, or `none`).
    pub host: String,
    /// Whether the server host is connected.
    pub connected: bool,
    /// Number of in-flight calls awaiting answers.
    pub pending: u32,
    /// Authenticated opaque player id, or empty.
    pub player: String,
    /// Player display name, or empty.
    pub name: String,
}

/// Call a read-only server query method.
#[og::returns("The request number. Refused for a malformed method name, oversized arguments or too many pending calls.")]
pub fn query(
    /// The world.
    world: World,
    /// The contract query method name (1 to 64 of letters, digits, '.', '_' and '-').
    method: String,
    /// Method arguments; omitted sends an empty object.
    #[og::optional]
    args: WireValue,
) -> Result<u32> {
}

/// Call a transactional server mutation method with an automatic idempotency key.
#[og::returns("The request number. Refused for a malformed method name, oversized arguments or too many pending calls.")]
pub fn mutate(
    /// The world.
    world: World,
    /// The contract mutation method name (1 to 64 of letters, digits, '.', '_' and '-').
    method: String,
    /// Method arguments; omitted sends an empty object.
    #[og::optional]
    args: WireValue,
) -> Result<u32> {
}

/// Call an external-IO server action method.
#[og::returns("The request number. Refused for a malformed method name, oversized arguments or too many pending calls.")]
pub fn action(
    /// The world.
    world: World,
    /// The contract action method name (1 to 64 of letters, digits, '.', '_' and '-').
    method: String,
    /// Method arguments; omitted sends an empty object.
    #[og::optional]
    args: WireValue,
) -> Result<u32> {
}

/// Read the answer to a server call once it has arrived at a tick boundary.
#[og::returns("Null while in flight, for an unknown request, or inside a lockstep system that writes shared state.")]
pub fn result(
    /// The world.
    world: World,
    /// The request number returned by query, mutate or action.
    request: u32,
) -> Option<ServerResult> {
}

/// Read a server notice announced by og.ServerNotice. The engine keeps the last 256.
#[og::returns("Null for an unknown or evicted notice, or inside a lockstep system that writes shared state.")]
pub fn notice(
    /// The world.
    world: World,
    /// og.ServerNotice.notice.
    notice: u32,
) -> Option<ServerNoticeData> {
}

/// Status of the game server connection and pending calls.
pub fn info(
    /// The world.
    world: World,
) -> ServerInfo {
}
