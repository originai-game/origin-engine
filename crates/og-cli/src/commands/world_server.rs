//! `og world-server`: the shared-world server (og-shared),
//! standalone on any host; `og world-server load`: the load test's
//! bot swarm against one, over WebSocket or WebTransport, optionally
//! shaped; `og world-server token`: an HS256 token for a self-hosted server,
//! as a game's own token endpoint would sign it; `og world-server cert`: a
//! self-signed WebTransport certificate a browser takes by its hash.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use og_shared::auth::{Rules, Verifier, parse_jwks, sign_hs256};
use og_shared::bots::{self, LoadDesc};
use og_shared::config::Config;
use og_shared::server::{KeySource, Server, load_jwks, serve_metrics};
use serde::Deserialize;
use serde_json::{Value, json};
use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::Path;
use std::time::{Duration, SystemTime, UNIX_EPOCH};

/// The design's budgets: what `load --gate` holds a run to.
pub const DOWN_BUDGET: f64 = 8.0 * 1024.0;
pub const UP_BUDGET: f64 = 1024.0;
pub const TICK_P99_BUDGET_S: f64 = 0.010;

fn invalid(m: impl std::fmt::Display) -> OgCliError {
    OgCliError::new("CLI_INVALID_ARGS", m.to_string())
}

/// The files a process holds besides its connections: listeners, the
/// runtime's polls and wakers, stdio, the store and the metrics.
const SPARE_FILES: u64 = 64;

/// Raise this process's soft limit on open files to its hard limit (a
/// shell's default soft limit, often 1024, holds about 1000 connections)
/// and return the limit now in force; `None` where the OS has no such limit.
#[cfg(unix)]
fn raise_open_files() -> Option<u64> {
    let mut lim = libc::rlimit {
        rlim_cur: 0,
        rlim_max: 0,
    };
    // SAFETY: getrlimit writes the struct it is given.
    if unsafe { libc::getrlimit(libc::RLIMIT_NOFILE, &mut lim) } != 0 {
        return None;
    }
    #[allow(unused_mut)]
    let mut want = lim.rlim_max;
    // macOS refuses a soft limit past kern.maxfilesperproc, and its hard
    // limit is often unlimited.
    #[cfg(target_os = "macos")]
    {
        let mut per_proc: libc::c_int = 0;
        let mut len = std::mem::size_of::<libc::c_int>();
        // SAFETY: the name is NUL-terminated and the value fits a c_int.
        let ok = unsafe {
            libc::sysctlbyname(
                c"kern.maxfilesperproc".as_ptr(),
                (&raw mut per_proc).cast(),
                &mut len,
                std::ptr::null_mut(),
                0,
            )
        } == 0;
        if ok && per_proc > 0 {
            want = want.min(per_proc as libc::rlim_t);
        }
    }
    if want > lim.rlim_cur {
        let raised = libc::rlimit {
            rlim_cur: want,
            rlim_max: lim.rlim_max,
        };
        // SAFETY: setrlimit reads the struct it is given.
        if unsafe { libc::setrlimit(libc::RLIMIT_NOFILE, &raised) } == 0 {
            lim.rlim_cur = want;
        }
    }
    Some(lim.rlim_cur)
}

#[cfg(not(unix))]
fn raise_open_files() -> Option<u64> {
    None
}

/// Raise the open-file limit; when even the hard limit is under `needed`,
/// return the limit in force.
fn short_of_open_files(needed: u64) -> Option<u64> {
    raise_open_files().filter(|&limit| limit < needed)
}

fn read_secret(path: &Path) -> Result<Vec<u8>, String> {
    let s = std::fs::read(path).map_err(|e| format!("cannot read {}: {e}", path.display()))?;
    let s = s.trim_ascii().to_vec();
    if s.len() < 32 {
        return Err(format!(
            "the secret in {} is {} bytes; use at least 32",
            path.display(),
            s.len()
        ));
    }
    Ok(s)
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldServerReq {
    #[serde(default)]
    pub listen: Option<String>,
    #[serde(default)]
    pub wt_listen: Option<String>,
    #[serde(default)]
    pub cert: Option<String>,
    #[serde(default)]
    pub key: Option<String>,
    #[serde(default)]
    pub config: Option<String>,
    #[serde(default)]
    pub auth: Option<String>,
    #[serde(default)]
    pub dev: bool,
    #[serde(default)]
    pub secret_file: Option<String>,
    #[serde(default)]
    pub jwks: Option<String>,
    #[serde(default)]
    pub audience: Option<String>,
    #[serde(default)]
    pub issuer: Option<String>,
    #[serde(default)]
    pub max_lifetime: Option<i64>,
    #[serde(default)]
    pub max_players: Option<usize>,
    #[serde(default)]
    pub metrics: Option<String>,
    #[serde(default)]
    pub store: Option<String>,
    #[serde(default)]
    pub quiet: bool,
}

pub struct WorldServerAction;

impl Action for WorldServerAction {
    type Req = WorldServerReq;
    type Resp = Value;

    const NAME: &'static str = "world-server";
    const CLI_PATH: &'static str = "world-server";
    const SUMMARY: &'static str = "Run a standalone authoritative world server";
    const SCOPE: Scope = Scope::Server;
    const BLOCKING: bool = true;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: WorldServerReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let dev = req.dev;
        let mut config = match req.config.as_deref() {
            Some(p) => {
                let path = ctx.resolve_caller_path(p);
                std::fs::read_to_string(&path)
                    .map_err(|e| e.to_string())
                    .and_then(|t| Config::parse(&t))
                    .map_err(|e| invalid(format!("{}: {e}", path.display())))?
            }
            None => Config::default(),
        };
        if let Some(n) = req.max_players {
            if n == 0 {
                return Err(invalid("--max-players takes a whole number above 0"));
            }
            config.max_players = n;
        }
        let needed = config.max_players as u64 + SPARE_FILES;
        if let Some(limit) = short_of_open_files(needed) {
            let holds = limit.saturating_sub(SPARE_FILES).max(1);
            eprintln!(
                "og world-server: {} players need {needed} open files but this host allows {limit}, so it serves {holds}: raise the hard limit to {needed} (`ulimit -Hn {needed}` as root, LimitNOFILE={needed} in a systemd unit, --ulimit nofile={needed} for docker)",
                config.max_players
            );
            config.max_players = holds as usize;
        }
        let store = req.store.as_deref().map(|s| ctx.resolve_caller_path(s));
        let listen: SocketAddr = req
            .listen
            .as_deref()
            .unwrap_or("127.0.0.1:47910")
            .parse()
            .map_err(|_| invalid("--listen takes an address such as 0.0.0.0:47910"))?;
        let max_lifetime_s = match req.max_lifetime {
            Some(n) if n > 0 => Some(n),
            Some(_) => return Err(invalid("--max-lifetime takes seconds above 0")),
            None => None,
        };
        let audience = req.audience.map(|a| Rules {
            audience: a,
            issuer: req.issuer,
            max_lifetime_s,
        });
        let auth_mode = req.auth.as_deref().unwrap_or(if dev { "none" } else { "" });
        let (verifier, keys) = match auth_mode {
            "none" if dev => (Verifier::None, KeySource::None),
            "none" => {
                return Err(invalid(
                    "--auth none is for local development only: add --dev",
                ));
            }
            "hs256" => match (req.secret_file.as_deref(), audience) {
                (Some(p), Some(a)) => {
                    let s = read_secret(&ctx.resolve_caller_path(p)).map_err(invalid)?;
                    (Verifier::hs256(&s, a), KeySource::None)
                }
                _ => return Err(invalid("--auth hs256 takes --secret-file and --audience")),
            },
            "jwks" => match (req.jwks.as_deref(), audience) {
                (Some(j), Some(a)) => {
                    let src = if j.starts_with("https://") {
                        KeySource::Url(j.into())
                    } else if let Some(rest) = j.strip_prefix("http://") {
                        let host = rest.split(['/', ':']).next().unwrap_or("");
                        if matches!(host, "127.0.0.1" | "localhost" | "[::1]") {
                            KeySource::Url(j.into())
                        } else {
                            return Err(invalid(
                                "--jwks remote URL must use https:// (plaintext http:// is allowed only for localhost/127.0.0.1)",
                            ));
                        }
                    } else {
                        KeySource::File(ctx.resolve_caller_path(j).to_string_lossy().into_owned())
                    };
                    let keys = load_jwks(&src)
                        .and_then(|t| parse_jwks(&t))
                        .map_err(invalid)?;
                    (Verifier::Jwks { keys, rules: a }, src)
                }
                _ => return Err(invalid("--auth jwks takes --jwks and --audience")),
            },
            "" => {
                return Err(invalid(
                    "name a verifier: --auth hs256 or --auth jwks (or --dev for local development)",
                ));
            }
            other => {
                return Err(invalid(format!(
                    "no verifier `{other}`: none, hs256 or jwks"
                )));
            }
        };
        let metrics_addr = match req.metrics.as_deref() {
            Some(a) => Some(
                a.parse::<SocketAddr>()
                    .map_err(|_| invalid("--metrics takes an address such as 127.0.0.1:9910"))?,
            ),
            None => None,
        };
        let quiet = req.quiet;
        let wt = match (
            req.wt_listen.as_deref(),
            req.cert.as_deref(),
            req.key.as_deref(),
        ) {
            (None, None, None) => None,
            (Some(a), Some(c), Some(k)) => {
                let addr: SocketAddr = a
                    .parse()
                    .map_err(|_| invalid("--wt-listen takes an address such as 0.0.0.0:47911"))?;
                let read = |f: &str| {
                    let p = ctx.resolve_caller_path(f);
                    std::fs::read_to_string(&p)
                        .map_err(|e| invalid(format!("cannot read {}: {e}", p.display())))
                };
                Some((addr, read(c)?, read(k)?))
            }
            _ => {
                return Err(invalid(
                    "WebTransport takes --wt-listen, --cert and --key together",
                ));
            }
        };
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a tokio runtime");
        let ok = rt.block_on(async move {
            let auth = verifier.name();
            let store = store.map(|p| {
                Box::new(og_shared::store::FileStore::new(p)) as Box<dyn og_shared::store::Store>
            });
            let mut server =
                match Server::start(listen, config.clone(), verifier, keys, !quiet, store).await {
                    Ok(s) => s,
                    Err(e) => {
                        eprintln!("og world-server: cannot start on {listen}: {e}");
                        return false;
                    }
                };
            if dev {
                eprintln!(
                    "og world-server: WARNING: --dev: tokens are not checked (--auth {auth}); never expose this server"
                );
            }
            println!(
                "world-server: ws://{} (auth {auth}, authority {}, {} m cells, radius {}, {} in sight, {} Hz, {} players)",
                server.addr,
                match config.authority {
                    og_shared::protocol::Authority::Validate => "validate",
                    og_shared::protocol::Authority::Simulate => "simulate",
                },
                config.cell_size,
                config.radius,
                config.max_visible,
                config.tick_hz,
                config.max_players
            );
            if let Some((addr, cert, key)) = &wt {
                match server.serve_webtransport(*addr, cert, key) {
                    Ok(a) => println!("world-server: https://{a}/ (WebTransport)"),
                    Err(e) => {
                        eprintln!("og world-server: cannot serve WebTransport on {addr}: {e}");
                        return false;
                    }
                }
            }
            if let Some(a) = metrics_addr {
                match serve_metrics(a, server.metrics.clone()).await {
                    Ok(m) => println!("world-server: metrics http://{m}/metrics"),
                    Err(e) => eprintln!("og world-server: cannot serve metrics on {a}: {e}"),
                }
            }
            wait_for_signal().await;
            println!("world-server: draining");
            server.drain("the server is shutting down");
            server.drained(Duration::from_secs(30)).await;
            println!("world-server: stopped");
            true
        });
        Ok(ActionOutput::new(json!({ "ok": ok }))
            .with_human("")
            .with_terminal_emitted(ctx.json)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

async fn wait_for_signal() {
    #[cfg(unix)]
    {
        use tokio::signal::unix::{SignalKind, signal};
        let mut term = signal(SignalKind::terminate()).expect("SIGTERM");
        tokio::select! {
            _ = term.recv() => {}
            _ = tokio::signal::ctrl_c() => {}
        }
    }
    #[cfg(not(unix))]
    let _ = tokio::signal::ctrl_c().await;
}

/// Read `og_shared_<name>` from a metrics endpoint's text.
fn scrape(addr: &str) -> Result<Vec<(String, f64)>, String> {
    let mut s = std::net::TcpStream::connect(addr)
        .map_err(|e| format!("cannot reach the metrics at {addr}: {e}"))?;
    s.set_read_timeout(Some(Duration::from_secs(5))).ok();
    write!(
        s,
        "GET /metrics HTTP/1.1\r\nhost: {addr}\r\nconnection: close\r\n\r\n"
    )
    .map_err(|e| e.to_string())?;
    let mut text = String::new();
    s.read_to_string(&mut text).map_err(|e| e.to_string())?;
    Ok(text
        .lines()
        .filter(|l| !l.starts_with('#'))
        .filter_map(|l| {
            let (k, v) = l.split_once(' ')?;
            Some((
                k.strip_prefix("og_shared_")?.to_string(),
                v.trim().parse().ok()?,
            ))
        })
        .collect())
}

/// Two scrapes of a server's metrics: what it did between them.
struct Window {
    a: Vec<(String, f64)>,
    b: Vec<(String, f64)>,
}

impl Window {
    fn new(a: &[(String, f64)], b: &[(String, f64)]) -> Window {
        Window {
            a: a.to_vec(),
            b: b.to_vec(),
        }
    }

    fn get(v: &[(String, f64)], n: &str) -> f64 {
        v.iter().find(|(k, _)| k == n).map_or(0.0, |(_, x)| *x)
    }

    fn last(&self, n: &str) -> f64 {
        Window::get(&self.b, n)
    }

    fn delta(&self, n: &str) -> f64 {
        Window::get(&self.b, n) - Window::get(&self.a, n)
    }

    /// The histogram `name`'s quantile `q` in the window, seconds: the upper
    /// bound of the bucket it falls in (`None` with no ticks, infinite past
    /// the last bound).
    fn quantile(&self, name: &str, q: f64) -> Option<f64> {
        let prefix = format!("{name}_bucket{{le=\"");
        let mut buckets: Vec<(f64, f64)> = self
            .b
            .iter()
            .filter_map(|(k, _)| {
                let le = k.strip_prefix(&prefix)?.strip_suffix("\"}")?;
                let bound = if le == "+Inf" {
                    f64::INFINITY
                } else {
                    le.parse().ok()?
                };
                Some((bound, self.delta(k)))
            })
            .collect();
        buckets.sort_by(|x, y| x.0.total_cmp(&y.0));
        let count = buckets.last()?.1;
        if count <= 0.0 {
            return None;
        }
        buckets
            .iter()
            .find(|(_, c)| *c >= q * count)
            .map(|(b, _)| *b)
    }

    fn json(&self) -> serde_json::Value {
        let q = |n: &str, p: f64| self.quantile(n, p).map(|t| t * 1e3);
        serde_json::json!({
            "players": self.last("players"),
            "tickMs": { "p50": q("tick_seconds", 0.5), "p99": q("tick_seconds", 0.99), "max": q("tick_seconds", 1.0) },
            "stepMs": { "p50": q("step_seconds", 0.5), "p99": q("step_seconds", 0.99), "max": q("step_seconds", 1.0) },
            "ticks": self.delta("tick_seconds_count"),
            "slowClosed": self.delta("slow_closed_total"),
            "rejected": self.delta("rejected_total"),
            "corrections": self.delta("corrections_total"),
            "bytesOut": self.delta("bytes_out_total"),
            "bytesIn": self.delta("bytes_in_total"),
        })
    }
}

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldServerLoadReq {
    #[serde(default)]
    pub url: Option<String>,
    #[serde(default)]
    pub cert_hash: Option<String>,
    #[serde(default)]
    pub bots: Option<usize>,
    #[serde(default)]
    pub area: Option<f64>,
    #[serde(default)]
    pub centre: Option<String>,
    #[serde(default)]
    pub areas: Option<usize>,
    #[serde(default)]
    pub spacing: Option<f64>,
    #[serde(default)]
    pub speed: Option<f32>,
    #[serde(default)]
    pub warmup: Option<f64>,
    #[serde(default)]
    pub seconds: Option<f64>,
    #[serde(default)]
    pub secret_file: Option<String>,
    #[serde(default)]
    pub audience: Option<String>,
    #[serde(default)]
    pub world: Option<String>,
    #[serde(default)]
    pub batch: Option<usize>,
    #[serde(default)]
    pub latency: Option<f64>,
    #[serde(default)]
    pub loss: Option<f64>,
    #[serde(default)]
    pub metrics: Option<String>,
    #[serde(default)]
    pub gate: bool,
}

pub struct WorldServerLoadAction;

impl Action for WorldServerLoadAction {
    type Req = WorldServerLoadReq;
    type Resp = Value;

    const NAME: &'static str = "world-server.load";
    const CLI_PATH: &'static str = "world-server load";
    const SUMMARY: &'static str = "Load-test a world server with simulated bots";
    const SCOPE: Scope = Scope::Server;
    const BLOCKING: bool = true;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: WorldServerLoadReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        use std::fmt::Write as _;
        let secret = req
            .secret_file
            .as_deref()
            .map(|p| read_secret(&ctx.resolve_caller_path(p)))
            .transpose()
            .map_err(invalid)?;
        let centre = match req.centre.as_deref() {
            Some(c) => {
                let v: Vec<f64> = c
                    .split(',')
                    .map(str::parse)
                    .collect::<Result<_, _>>()
                    .map_err(|_| invalid("--centre takes X,Z"))?;
                if v.len() != 2 {
                    return Err(invalid("--centre takes X,Z"));
                }
                [v[0], v[1]]
            }
            None => [0.0, 0.0],
        };
        let latency_ms = match req.latency.unwrap_or(0.0) {
            l if (0.0..=2000.0).contains(&l) => l,
            _ => return Err(invalid("--latency takes milliseconds from 0 to 2000")),
        };
        let loss = match req.loss.unwrap_or(0.0) {
            l if (0.0..=50.0).contains(&l) => l / 100.0,
            _ => return Err(invalid("--loss takes a percentage from 0 to 50")),
        };
        let cert_hashes = req
            .cert_hash
            .as_deref()
            .map(og_shared::wt::parse_hash)
            .transpose()
            .map_err(invalid)?
            .into_iter()
            .collect();
        let mut desc = LoadDesc {
            url: req.url.unwrap_or_else(|| "ws://127.0.0.1:47910/".into()),
            bots: req.bots.unwrap_or(200),
            area: req.area.unwrap_or(640.0),
            centre,
            areas: req.areas.unwrap_or(1),
            spacing: req.spacing.unwrap_or(4096.0),
            speed: req.speed.unwrap_or(4.0),
            warmup: req.warmup.unwrap_or(5.0),
            seconds: req.seconds.unwrap_or(20.0),
            audience: req.audience.unwrap_or_default(),
            secret,
            world: req.world.unwrap_or_else(|| "main".into()),
            batch: req.batch.unwrap_or(50),
            cert_hashes,
            latency_ms,
            loss,
            seed: SystemTime::now()
                .duration_since(UNIX_EPOCH)
                .map_or(1, |d| d.as_nanos() as u64),
        };
        let joining = (desc.bots / desc.batch.max(1)) as f64 * 0.05;
        desc.warmup += joining;
        let per_bot = if desc.latency_ms > 0.0 || desc.loss > 0.0 {
            4
        } else {
            1
        };
        let needed = desc.bots as u64 * per_bot + SPARE_FILES;
        if let Some(limit) = short_of_open_files(needed) {
            eprintln!(
                "og world-server load: {} bots need {needed} open files but this host allows {limit}: raise the hard limit to {needed} (`ulimit -Hn {needed}` as root)",
                desc.bots
            );
        }
        let rt = tokio::runtime::Builder::new_multi_thread()
            .enable_all()
            .build()
            .expect("a tokio runtime");
        let scrapes = req.metrics.map(|addr| {
            let (warmup, seconds) = (desc.warmup, desc.seconds);
            std::thread::spawn(move || {
                std::thread::sleep(Duration::from_secs_f64(warmup));
                let first = scrape(&addr);
                std::thread::sleep(Duration::from_secs_f64((seconds - 0.5).max(0.1)));
                (first, scrape(&addr))
            })
        });
        let reps = rt.block_on(bots::run(desc.clone()));
        let s = bots::summarize(&reps);
        let window = match scrapes.map(|t| t.join().expect("the scrape thread")) {
            Some((Ok(a), Ok(b))) => Some(Window::new(&a, &b)),
            Some((a, b)) => {
                for e in [a.err(), b.err()].into_iter().flatten() {
                    eprintln!("og world-server load: {e}");
                }
                None
            }
            None => None,
        };
        let tick_p99 = window
            .as_ref()
            .and_then(|w| w.quantile("tick_seconds", 0.99));
        let mut failures = Vec::new();
        if req.gate {
            if s.joined < s.bots {
                failures.push(format!(
                    "{} of {} bots joined ({:?})",
                    s.joined, s.bots, s.refused
                ));
            }
            if s.down[1] > DOWN_BUDGET {
                failures.push(format!(
                    "down p95 {:.0} B/s is over {DOWN_BUDGET} B/s",
                    s.down[1]
                ));
            }
            if s.up[1] > UP_BUDGET {
                failures.push(format!("up p95 {:.0} B/s is over {UP_BUDGET} B/s", s.up[1]));
            }
            if s.errors > 0 {
                failures.push(format!("{} messages did not decode", s.errors));
            }
            match tick_p99 {
                Some(t) if t > TICK_P99_BUDGET_S => {
                    failures.push(format!("server tick p99 ≤ {:.1} ms is over 10 ms", t * 1e3))
                }
                None => failures.push("no server tick time: pass --metrics HOST:PORT".into()),
                _ => {}
            }
            if let Some(w) = &window
                && w.delta("slow_closed_total") > 0.0
            {
                failures.push(format!(
                    "the server closed {} connections that fell behind",
                    w.delta("slow_closed_total")
                ));
            }
        }
        let j = json!({
            "bots": s.bots, "joined": s.joined, "refused": s.refused,
            "transport": if desc.url.starts_with("https://") { "wt" } else { "ws" },
            "shaping": { "latencyMs": desc.latency_ms, "lossPercent": desc.loss * 100.0 },
            "delivery": {
                "delivered": s.delivered,
                "addedMs": { "p50": s.added_ms[0], "p99": s.added_ms[1] },
                "gapMs": { "p50": s.gap_ms[0], "p99": s.gap_ms[1], "max": s.gap_ms[2] },
            },
            "area": desc.area, "areas": desc.areas, "speed": desc.speed, "seconds": desc.seconds,
            "downBytesPerSecond": { "mean": s.down[0], "p95": s.down[1], "max": s.down[2] },
            "upBytesPerSecond": { "mean": s.up[0], "p95": s.up[1], "max": s.up[2] },
            "inSight": { "mean": s.in_sight_mean, "max": s.in_sight_max }, "othersMax": s.others_max,
            "updatesPerSecond": s.updates_per_s, "corrections": s.corrections, "errors": s.errors, "early": s.early, "stale": s.stale, "moved": s.moved,
            "server": window.as_ref().map(Window::json),
            "gate": if req.gate { json!({ "pass": failures.is_empty(), "failures": failures }) } else { Value::Null },
        });
        let mut human = String::new();
        let _ = writeln!(
            human,
            "bots        {} joined of {} ({} areas of {} m square at {} m/s, {} s measured)",
            s.joined, s.bots, desc.areas, desc.area, desc.speed, desc.seconds
        );
        let _ = writeln!(
            human,
            "down        mean {:.0} B/s  p95 {:.0} B/s  max {:.0} B/s   (budget {DOWN_BUDGET} B/s)",
            s.down[0], s.down[1], s.down[2]
        );
        let _ = writeln!(
            human,
            "up          mean {:.0} B/s  p95 {:.0} B/s  max {:.0} B/s   (budget {UP_BUDGET} B/s)",
            s.up[0], s.up[1], s.up[2]
        );
        let _ = writeln!(
            human,
            "in sight    mean {:.1}  max {}  (others counted, max {})",
            s.in_sight_mean, s.in_sight_max, s.others_max
        );
        let _ = writeln!(
            human,
            "updates     {:.0} a second per client; {} corrections, {} decode errors, {} stale, {} ahead of their enters",
            s.updates_per_s, s.corrections, s.errors, s.stale, s.early
        );
        let _ = writeln!(
            human,
            "delivery    {} over {} ms added RTT, {}% loss: {:.1}% of snapshots arrived; delay past the fastest p50 {:.1} ms p99 {:.1} ms; gaps p50 {:.1} ms p99 {:.1} ms max {:.1} ms",
            if desc.url.starts_with("https://") {
                "WebTransport"
            } else {
                "WebSocket"
            },
            desc.latency_ms,
            desc.loss * 100.0,
            s.delivered * 100.0,
            s.added_ms[0],
            s.added_ms[1],
            s.gap_ms[0],
            s.gap_ms[1],
            s.gap_ms[2]
        );
        if let Some(w) = &window {
            let q = |n: &str, p: f64| {
                w.quantile(n, p)
                    .map_or("-".into(), |t| format!("≤ {:.1}", t * 1e3))
            };
            let _ = writeln!(
                human,
                "server      tick p50 {} ms  p99 {} ms  (step alone p50 {} ms  p99 {} ms; budget p99 10 ms); {} players, {} slow closes",
                q("tick_seconds", 0.5),
                q("tick_seconds", 0.99),
                q("step_seconds", 0.5),
                q("step_seconds", 0.99),
                w.last("players"),
                w.delta("slow_closed_total")
            );
        }
        for r in &s.refused {
            let _ = writeln!(human, "refused     {r}");
        }
        if req.gate {
            let _ = writeln!(
                human,
                "gate        {}",
                if failures.is_empty() {
                    "pass".to_string()
                } else {
                    format!("FAIL: {}", failures.join("; "))
                }
            );
        }
        let ok = failures.is_empty();
        Ok(ActionOutput::new(stamp_ok(j, ok))
            .with_human(human)
            .with_exit_code(if ok { 0 } else { 1 }))
    }
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldServerCertReq {
    pub out_cert: String,
    pub out_key: String,
    #[serde(default)]
    pub name: Vec<String>,
    #[serde(default)]
    pub days: Option<u32>,
}

pub struct WorldServerCertAction;

impl Action for WorldServerCertAction {
    type Req = WorldServerCertReq;
    type Resp = Value;

    const NAME: &'static str = "world-server.cert";
    const CLI_PATH: &'static str = "world-server cert";
    const SUMMARY: &'static str = "Generate a self-signed TLS certificate for world-server";
    const SCOPE: Scope = Scope::Server;
    const BLOCKING: bool = true;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: WorldServerCertReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let names = if req.name.is_empty() {
            vec!["localhost".into(), "127.0.0.1".into()]
        } else {
            req.name
        };
        let days = req.days.unwrap_or(10);
        let c = og_shared::cert::self_signed(&names, days).map_err(invalid)?;
        let out_cert = ctx.resolve_caller_path(&req.out_cert);
        let out_key = ctx.resolve_caller_path(&req.out_key);
        std::fs::write(&out_cert, &c.cert_pem)
            .and_then(|_| write_private_file(&out_key, c.key_pem.as_bytes()))
            .map_err(|e| OgCliError::new("CLI_IO_ERROR", e.to_string()))?;
        let hash: String = c.sha256.iter().map(|b| format!("{b:02x}")).collect();
        Ok(ActionOutput::new(json!({ "ok": true, "sha256": hash })).with_human(hash))
    }
}

fn write_private_file(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    use std::io::Write;
    let mut opts = std::fs::OpenOptions::new();
    opts.create(true).write(true).truncate(true);
    #[cfg(unix)]
    {
        use std::os::unix::fs::OpenOptionsExt;
        opts.mode(0o600);
    }
    let mut f = opts.open(path)?;
    f.write_all(bytes)?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        let _ = f.set_permissions(std::fs::Permissions::from_mode(0o600));
    }
    Ok(())
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct WorldServerTokenReq {
    pub secret_file: String,
    pub audience: String,
    pub sub: String,
    #[serde(default)]
    pub name: Option<String>,
    #[serde(default)]
    pub world: Option<String>,
    #[serde(default)]
    pub ttl: Option<u64>,
}

pub struct WorldServerTokenAction;

impl Action for WorldServerTokenAction {
    type Req = WorldServerTokenReq;
    type Resp = Value;

    const NAME: &'static str = "world-server.token";
    const CLI_PATH: &'static str = "world-server token";
    const SUMMARY: &'static str = "Mint a signed world-server auth token";
    const SCOPE: Scope = Scope::Server;
    const BLOCKING: bool = true;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: WorldServerTokenReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let secret = read_secret(&ctx.resolve_caller_path(&req.secret_file)).map_err(invalid)?;
        let ttl = req.ttl.unwrap_or(300);
        let now = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .map_or(0, |d| d.as_secs());
        let mut claims = json!({
            "aud": req.audience,
            "sub": req.sub,
            "iat": now,
            "exp": now + ttl,
        });
        if let Some(n) = req.name {
            claims["name"] = n.into();
        }
        if let Some(w) = req.world {
            claims["world"] = w.into();
        }
        let token = sign_hs256(&secret, &claims);
        Ok(ActionOutput::new(json!({ "ok": true, "token": token })).with_human(token))
    }
}
