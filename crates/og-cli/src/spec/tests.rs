//! Contract tests for `CommandSpec`, mandatory `ArgSpec`/`OptionSpec` docs,
//! compact <=24 MCP tool surface, and `image_pointers` coverage.

use super::*;
use serde_json::json;

#[test]
fn every_command_arg_and_option_has_non_empty_doc() {
    for spec in commands() {
        assert!(
            spec.summary.trim().len() >= 8,
            "og {}: summary too short: {:?}",
            spec.path,
            spec.summary
        );
        for arg in spec.arg_specs() {
            assert!(
                arg.doc.trim().len() >= 8,
                "og {} <{}>: ArgSpec.doc must be non-empty (>= 8 chars), got {:?}",
                spec.path,
                arg.name,
                arg.doc
            );
        }
        for opt in spec.option_specs() {
            assert!(
                opt.doc.trim().len() >= 8,
                "og {} --{}: OptionSpec.doc must be non-empty (>= 8 chars), got {:?}",
                spec.path,
                opt.name,
                opt.doc
            );
        }
    }
}

#[test]
fn mcp_tools_list_is_compact_typed_and_excludes_blocking_daemons() {
    let tools = mcp_tools();
    assert!(
        tools.len() <= MCP_TOOLS_MAX_COUNT,
        "MCP tools/list must expose <= {MCP_TOOLS_MAX_COUNT} tools, got {}",
        tools.len()
    );
    assert_eq!(tools.len(), 24, "exact 24 compact MCP tools expected");

    let serialized = serde_json::to_string(&json!({ "tools": tools })).unwrap();
    assert!(
        serialized.len() <= MCP_TOOLS_LIST_MAX_BYTES,
        "MCP tools/list JSON {} bytes exceeds hard cap {} bytes",
        serialized.len(),
        MCP_TOOLS_LIST_MAX_BYTES
    );

    let names: Vec<&str> = tools.iter().filter_map(|t| t["name"].as_str()).collect();
    for blocked in ["dev", "serve", "ui", "mcp"] {
        assert!(
            !names.contains(&blocked),
            "blocking daemon `{blocked}` must not appear in MCP tools/list"
        );
    }

    // `add` schema must never embed full `add_content.$defs`.
    let add_tool = tools.iter().find(|t| t["name"] == "add").expect("add tool");
    assert!(add_tool["inputSchema"].get("$defs").is_none());

    let add_content = commands()
        .into_iter()
        .find(|c| c.path == "add content")
        .expect("add content spec");
    assert!(add_content.schema().get("$defs").is_none());

    // `create` includes `--engine`.
    let create = commands()
        .into_iter()
        .find(|c| c.path == "create")
        .expect("create spec");
    assert!(
        create.option_specs().iter().any(|o| o.name == "engine"),
        "create must declare --engine option"
    );

    // Core visual commands declare image_pointers for MCP auto-attachment.
    for path in [
        "render",
        "run",
        "test",
        "probe",
        "preview ui",
        "preview style",
        "preview vfx",
        "preview terrain",
        "preview model",
        "inspect ui",
        "inspect art",
        "inspect frame",
        "inspect compare",
        "inspect model",
        "inspect sprite",
        "inspect video",
    ] {
        let spec = commands()
            .into_iter()
            .find(|c| c.path == path)
            .unwrap_or_else(|| panic!("missing spec {path}"));
        assert!(
            !spec.image_outputs().is_empty(),
            "`og {path}` must declare image_pointers for MCP PNG attachment"
        );
    }
}
