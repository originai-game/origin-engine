//! The native hosts' logger: what the engine's own crates say, and the
//! errors of wgpu, on stderr.
//!
//! wgpu answers a failed driver call with a device lost for no stated
//! reason; which call it was and the driver's code are only in its log. Its
//! warnings are left out, and an error it repeats is written once.

use std::io::Write as _;
use std::sync::Mutex;

/// Writes the log to stderr, up to `level`. The first call in a process
/// counts.
pub fn log_to_stderr(level: log::LevelFilter) {
    static LOG: EngineLog = EngineLog {
        last: Mutex::new(String::new()),
    };
    if log::set_logger(&LOG).is_ok() {
        log::set_max_level(level);
    }
}

struct EngineLog {
    /// The last line written.
    last: Mutex<String>,
}

fn of_wgpu(m: &log::Metadata) -> bool {
    ["wgpu", "naga"].iter().any(|t| m.target().starts_with(t))
}

impl EngineLog {
    /// The line to write for `r`, if any.
    fn line(&self, r: &log::Record) -> Option<String> {
        if !log::Log::enabled(self, r.metadata()) {
            return None;
        }
        let line = format!("{} {}", r.level(), r.args());
        let mut last = self.last.lock().unwrap_or_else(|e| e.into_inner());
        if of_wgpu(r.metadata()) && *last == line {
            return None;
        }
        last.clone_from(&line);
        Some(line)
    }
}

impl log::Log for EngineLog {
    fn enabled(&self, m: &log::Metadata) -> bool {
        match of_wgpu(m) {
            true => m.level() == log::Level::Error,
            false => m.level() <= log::Level::Warn && m.target().starts_with("og_"),
        }
    }

    /// A line that cannot be written is lost: `eprintln!` would panic, and
    /// stderr is a pipe that is full while its reader falls behind.
    fn log(&self, r: &log::Record) {
        if let Some(line) = self.line(r) {
            let _ = writeln!(std::io::stderr(), "{line}");
        }
    }

    fn flush(&self) {}
}

#[cfg(test)]
mod tests {
    use super::*;
    use log::Level::{Error, Warn};

    #[test]
    fn wgpus_errors_are_told_once_in_a_row_and_its_warnings_never() {
        let log = EngineLog {
            last: Mutex::new(String::new()),
        };
        let told = |level, target: &str, text: &str| {
            let mut r = log::Record::builder();
            let r = r.level(level).target(target);
            log.line(&r.args(format_args!("{text}")).build())
        };
        let failed = "Root signature creation failed: 0x80070057";
        let line = Some(format!("ERROR {failed}"));
        assert_eq!(told(Error, "wgpu_hal::dx12::device", failed), line);
        assert_eq!(told(Error, "wgpu_hal::dx12::device", failed), None);
        assert_eq!(told(Warn, "wgpu_core::device", "slow"), None);
        assert_eq!(told(Error, "wgpu_core::device", failed), None);
        assert_eq!(told(Error, "winit::window", "other"), None);
        // The engine's own are told each time; after them wgpu's is new again.
        assert!(told(Warn, "og_render::lights", "left out").is_some());
        assert!(told(Warn, "og_render::lights", "left out").is_some());
        assert_eq!(told(Error, "wgpu_hal::dx12::device", failed), line);
    }
}
