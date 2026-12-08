//! `og inspect flow`: a project's flows (og.flow) as facts, read from its sources.
//!
//! - `og inspect flow [--project <dir>] [--json]`: each flow dialogue's nodes, their
//!   segments (footage, live or both; duration; window or hold), the
//!   footage and scenes they name with whether each exists and whether the
//!   footage is still a placeholder, and where each choice leads.
//! - `og inspect flow [--project <dir>] --routes [--json]`: every route from a flow's start
//!   to an ending, as the choices, outcomes and cuts that take it, and the
//!   endings no route reaches.
//!
//! The project.ts `flow` dialogue comes first. A route through a logic
//! node's condition is marked `condition`: it is taken only when the
//! story's variables send it that way.

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use crate::project::Project;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::Deserialize;
use serde_json::Value;
use std::fmt::Write as _;

#[derive(Clone, Debug, Default, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectFlowReq {
    /// Enumerate every route from start to ending instead of listing nodes.
    #[serde(default)]
    pub routes: bool,
}

pub struct InspectFlowAction;

impl Action for InspectFlowAction {
    type Req = InspectFlowReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.flow";
    const CLI_PATH: &'static str = "inspect flow";
    const SUMMARY: &'static str = "Read story segments and reachable routes";
    const SCOPE: Scope = Scope::Author;

    fn run(
        &self,
        ctx: &ProjectCtx,
        req: InspectFlowReq,
    ) -> Result<ActionOutput<Value>, OgCliError> {
        let root = ctx.require_root()?;
        let p = Project::open(root).map_err(|e| OgCliError::new("CLI_PROJECT_ERROR", e))?;
        let facts = if req.routes {
            og_cook::cook::flow::routes(&p.root)
        } else {
            og_cook::cook::flow::list(&p.root)
        }
        .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
        let human = if req.routes {
            format_routes(&facts)
        } else {
            format_list(&facts)
        };
        Ok(ActionOutput::new(stamp_ok(facts, true)).with_human(human))
    }
}

fn s(v: &Value) -> String {
    match v {
        Value::String(t) => t.clone(),
        Value::Null => "-".into(),
        v => v.to_string(),
    }
}

fn format_list(facts: &Value) -> String {
    let mut out = String::new();
    let flows = facts["flows"].as_array().cloned().unwrap_or_default();
    if flows.is_empty() {
        let _ = writeln!(
            out,
            "og inspect flow: no dialogue under assets/ has a flow node (an `og-flow` header)"
        );
    }
    for f in flows {
        let declared = if f["declared"] == true {
            " (project.ts flow)"
        } else {
            ""
        };
        let _ = writeln!(out, "{} ({}){declared}", s(&f["dialogue"]), s(&f["file"]));
        for n in f["nodes"].as_array().into_iter().flatten() {
            let seg = &n["segment"];
            let w = &seg["window"];
            let timing = if seg["hold"].is_number() {
                format!("hold {}", s(&seg["hold"]))
            } else if w.is_object() {
                format!(
                    "window {}-{}, cut {}",
                    s(&w["open"]),
                    s(&w["lock"]),
                    s(&w["cut"])
                )
            } else {
                String::new()
            };
            let end = n["ending"]
                .as_str()
                .map(|e| format!(" ending {e}"))
                .unwrap_or_default();
            let _ = writeln!(
                out,
                "  {}: {} {} {}s {timing}{end}",
                s(&n["node"]),
                s(&seg["id"]),
                s(&seg["kind"]),
                s(&seg["duration"])
            );
            for c in n["choices"].as_array().into_iter().flatten() {
                let how = c["outcome"]
                    .as_str()
                    .map(|o| format!("#outcome:{o}"))
                    .unwrap_or_else(|| format!("choice {}", s(&c["index"])));
                let _ = writeln!(
                    out,
                    "    {how} -> {}",
                    c["to"]
                        .as_array()
                        .map(|t| t.iter().map(s).collect::<Vec<_>>().join(", "))
                        .unwrap_or_default()
                );
            }
            if let Some(next) = n["next"].as_array().filter(|t| !t.is_empty()) {
                let _ = writeln!(
                    out,
                    "    cut -> {}",
                    next.iter().map(s).collect::<Vec<_>>().join(", ")
                );
            }
            for p in n["problems"].as_array().into_iter().flatten() {
                let _ = writeln!(out, "    ! {}", s(p));
            }
        }
    }
    out
}

fn format_routes(facts: &Value) -> String {
    let mut out = String::new();
    for f in facts["flows"].as_array().into_iter().flatten() {
        let routes = f["routes"].as_array().cloned().unwrap_or_default();
        let _ = writeln!(
            out,
            "{} ({}): {} route(s){}",
            s(&f["dialogue"]),
            s(&f["file"]),
            routes.len(),
            if f["truncated"] == true {
                ", truncated"
            } else {
                ""
            }
        );
        for r in &routes {
            let steps: Vec<String> = r["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|st| {
                    let take = if let Some(o) = st["advance"].as_str() {
                        format!("advance:{o}")
                    } else if st["choose"].is_number() {
                        format!("choose:{}", s(&st["choose"]))
                    } else {
                        "cut".into()
                    };
                    let cond = if st["condition"] == true { "?" } else { "" };
                    format!("{} {take}{cond}", s(&st["node"]))
                })
                .collect();
            let _ = writeln!(
                out,
                "  -> {} ({}): {}",
                s(&r["end"]),
                s(&r["ending"]),
                steps.join(" | ")
            );
        }
        if let Some(u) = f["unreached"].as_array().filter(|u| !u.is_empty()) {
            let _ = writeln!(
                out,
                "  ! no route reaches ending(s) {}",
                u.iter().map(s).collect::<Vec<_>>().join(", ")
            );
        }
        if let Some(u) = f["unreachableNodes"].as_array().filter(|u| !u.is_empty()) {
            let _ = writeln!(
                out,
                "  ! unreachable node(s) {}",
                u.iter().map(s).collect::<Vec<_>>().join(", ")
            );
        }
        if let Some(cs) = f["cycles"].as_array().filter(|c| !c.is_empty()) {
            let list: Vec<String> = cs
                .iter()
                .map(|c| format!("{} -> {}", s(&c["from"]), s(&c["to"])))
                .collect();
            let _ = writeln!(out, "  cycle(s): {}", list.join(", "));
        }
    }
    out
}
