//! `og relay [--port P] [--host <ip>] [--latency MS] [--jitter MS] [--loss PCT]
//! [--seed N]`: a local WebSocket relay for rooms
//! (og-net's relay), so native runs play together:
//! `og run --room ws://127.0.0.1:P/<room>` in two terminals (or two
//! playtest processes) join room `<room>` and their engines exchange
//! inputs and hashes through it (og.net's lockstep). It prints one line
//! when listening and one per join and departure, and runs until a signal.
//! `--latency`, `--jitter`, `--loss` and `--seed` make it a bad network
//! (og-net's `Shaping`): every frame held, unreliable ones dropped and
//! reordered, to test rollback and stalls against.

use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use og_net::relay::{DEFAULT_PORT, Relay, Shaping};
use serde::Deserialize;
use serde_json::{Value, json};
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::time::Duration;

const USAGE: &str =
    "usage: og relay [--port P] [--host <ip>] [--latency MS] [--jitter MS] [--loss PCT] [--seed N]";

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct RelayReq {
    /// Listen port (0 for an ephemeral port; default 47890).
    #[serde(default)]
    pub port: Option<u16>,
    /// Listen IP address (default `127.0.0.1`).
    #[serde(default)]
    pub host: Option<String>,
    /// Added latency in milliseconds.
    #[serde(default)]
    pub latency: Option<u32>,
    /// Added jitter in milliseconds.
    #[serde(default)]
    pub jitter: Option<u32>,
    /// Unreliable packet loss percentage (0..=100).
    #[serde(default)]
    pub loss: Option<u32>,
    /// Shaping RNG seed.
    #[serde(default)]
    pub seed: Option<u64>,
}

pub struct RelayAction;

impl Action for RelayAction {
    type Req = RelayReq;
    type Resp = Value;

    const NAME: &'static str = "relay";
    const CLI_PATH: &'static str = "relay";
    const SUMMARY: &'static str = "Run a standalone multiplayer relay service";
    const SCOPE: Scope = Scope::Server;
    const BLOCKING: bool = true;

    fn run(&self, _ctx: &ProjectCtx, req: RelayReq) -> Result<ActionOutput<Value>, OgCliError> {
        let port = req.port.unwrap_or(DEFAULT_PORT);
        let host = match req.host.as_deref() {
            None => IpAddr::V4(Ipv4Addr::LOCALHOST),
            Some(v) => v.parse::<IpAddr>().map_err(|_| {
                OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("--host takes an IP address such as 0.0.0.0. {USAGE}"),
                )
            })?,
        };
        let mut shaping = Shaping::default();
        if let Some(n) = req.latency {
            shaping.latency_ms = n;
        }
        if let Some(n) = req.jitter {
            shaping.jitter_ms = n;
        }
        if let Some(n) = req.loss {
            if n > 100 {
                return Err(OgCliError::new(
                    "CLI_INVALID_ARGS",
                    format!("--loss takes a whole number (percent, 0 to 100). {USAGE}"),
                ));
            }
            shaping.loss_percent = n;
        }
        if let Some(n) = req.seed {
            shaping.seed = n;
        }
        let relay = Relay::bind_shaped(SocketAddr::new(host, port), shaping).map_err(|e| {
            OgCliError::new(
                "CLI_RELAY_ERROR",
                format!("cannot listen on {host}:{port}: {e}; pick another --port"),
            )
        })?;
        println!(
            "relay: ws://{host}:{}/<room> (og run --room ws://{host}:{}/<room>)",
            relay.port(),
            relay.port()
        );
        if shaping != Shaping::default() {
            println!(
                "relay: shaped: {} ms latency, up to {} ms jitter, {} % of unreliable messages lost (seed {})",
                shaping.latency_ms, shaping.jitter_ms, shaping.loss_percent, shaping.seed
            );
        }
        loop {
            for line in relay.take_log() {
                println!("{line}");
            }
            std::thread::sleep(Duration::from_millis(50));
        }
        #[allow(unreachable_code)]
        Ok(ActionOutput::new(json!({ "ok": true })))
    }
}
