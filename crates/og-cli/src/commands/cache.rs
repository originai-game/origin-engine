use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_cook::cook::cache::{Store, default_path, max_bytes};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct CacheGcReq {
    /// Maximum shared content cache size in bytes.
    #[serde(default)]
    pub max_bytes: Option<u64>,
}

pub struct CacheGcAction;

impl Action for CacheGcAction {
    type Req = CacheGcReq;
    type Resp = Value;

    const NAME: &'static str = "cache.gc";
    const CLI_PATH: &'static str = "cache gc";
    const SUMMARY: &'static str = "Trim the shared content cache";
    const SCOPE: Scope = Scope::Author;

    fn run(&self, _ctx: &ProjectCtx, req: CacheGcReq) -> Result<ActionOutput<Value>, OgCliError> {
        let cap = req.max_bytes.unwrap_or_else(max_bytes);
        let path = default_path().ok_or_else(|| {
            OgCliError::new(
                "CLI_CACHE_ERROR",
                "cook cache is disabled or no home directory is available",
            )
        })?;
        let report = Store::new(path.clone())
            .gc(cap)
            .map_err(|e| OgCliError::new("CLI_CACHE_ERROR", e.to_string()))?;
        let payload = serde_json::json!({
            "path": path,
            "max_bytes": cap,
            "before": report.before,
            "after": report.after,
            "removed": report.removed,
        });
        let human = format!(
            "{}: {} → {} bytes; {} files removed (cap {cap})",
            path.display(),
            report.before,
            report.after,
            report.removed
        );
        Ok(ActionOutput::new(stamp_ok(payload, true)).with_human(human))
    }
}
