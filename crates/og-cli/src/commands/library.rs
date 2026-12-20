//! Public catalogue of this CLI build. Only a listed digest can select a blob.
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};

#[derive(Serialize, Deserialize)]
struct Entry {
    path: String,
    sha256: String,
    size: u64,
    licence: String,
    source: String,
}

fn catalog() -> Vec<Entry> {
    serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/library.json")))
        .expect("built-in asset library")
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Search {
    /// Match all words in the path or provenance, or supply a digest.
    query: Option<String>,
}

pub struct List;
impl Action for List {
    type Req = Search;
    type Resp = Value;
    const NAME: &'static str = "library.list";
    const CLI_PATH: &'static str = "library list";
    const SUMMARY: &'static str =
        "List reusable public assets in this engine without contacting a service";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "query",
        required: false,
        variadic: false,
    }];

    fn run(&self, _: &ProjectCtx, req: Search) -> Result<ActionOutput<Value>, OgCliError> {
        let query = req.query.unwrap_or_default().to_lowercase();
        let mut files = catalog();
        files.retain(|f| {
            let terms = format!("{} {} {}", f.path, f.source, f.sha256).to_lowercase();
            query.split_whitespace().all(|word| terms.contains(word))
        });
        let human = files
            .iter()
            .map(|f| format!("{}  {}  {}", f.sha256, f.path, f.licence))
            .collect::<Vec<_>>()
            .join("\n");
        Ok(ActionOutput::new(json!({"files": files})).with_human(human))
    }
}

#[derive(Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct Fetch {
    /// Full digest from `og library list`.
    sha256: String,
}

pub struct Get;
impl Action for Get {
    type Req = Fetch;
    type Resp = Value;
    const NAME: &'static str = "library.get";
    const CLI_PATH: &'static str = "library get";
    const SUMMARY: &'static str = "Verify a library file in the shared cache or install it from OG_ASSETS_MIRROR (directory or HTTPS). OG_ASSETS_MODE=offline permits local files only. Prints the cache path; copy it before editing";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "sha256",
        required: true,
        variadic: false,
    }];

    fn run(&self, _: &ProjectCtx, req: Fetch) -> Result<ActionOutput<Value>, OgCliError> {
        let file = catalog()
            .into_iter()
            .find(|f| f.sha256 == req.sha256)
            .ok_or_else(|| {
                OgCliError::new(
                    "CLI_INVALID_ARGS",
                    "Unknown public digest. Run `og library list` for this engine.",
                )
            })?;
        let path = og_cook::cook::library_blob(&file.sha256, file.size)
            .map_err(|e| OgCliError::new("CLI_LIBRARY_ERROR", e))?;
        Ok(ActionOutput::new(json!({"file": file, "cachePath": path}))
            .with_human(path.display().to_string()))
    }
}
