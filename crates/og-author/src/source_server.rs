//! Pure server contract and database schema evaluation.
//!
//! Runs `project.ts`'s optional `server.contract` and `server.db` declarations
//! inside the closed QuickJS realm (no host I/O, never importing server handlers
//! or game code), validates their structure, and emits ambient module
//! augmentations for `@origingame/engine/server-client`.

use super::{generator::Program, source_project::Project};
use serde_json::Value;
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// Evaluated server contract declarations and validated DB metadata.
pub struct ServerTypes {
    /// TypeScript ambient declaration text augmenting `@origingame/engine/server-client`.
    pub declaration: String,
}

/// Evaluates `project.input.server`'s pure contract and DB declarations, returning
/// `Ok(None)` when the project declares no `server` section.
pub fn declarations(root: &Path, project: &Project) -> Result<Option<ServerTypes>, String> {
    let Some(server) = &project.input.server else {
        return Ok(None);
    };
    if let Some(db_path) = &server.db {
        let program = Program::prepare_value_with_overlay(root, db_path, &BTreeMap::new())?;
        let data = program.run_ir()?;
        let value = data.root().into_json();
        validate_database(db_path, &value)?;
    }
    let declaration = if let Some(contract_path) = &server.contract {
        let program = Program::prepare_value_with_overlay(root, contract_path, &BTreeMap::new())?;
        let data = program.run_ir()?;
        let value = data.root().into_json();
        render_contract_dts(contract_path, &value)?
    } else {
        String::from(
            "// Generated server contract types (no server.contract declared).\nexport {};\n",
        )
    };
    Ok(Some(ServerTypes { declaration }))
}

fn validate_method_name(file: &str, section: &str, name: &str) -> Result<(), String> {
    if name.is_empty()
        || name.len() > 128
        || !name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'_' | b'-' | b':' | b'/'))
    {
        return Err(format!(
            "{file}: invalid {section} name {name:?} (expected ASCII identifier/path)"
        ));
    }
    Ok(())
}

fn render_contract_dts(file: &str, root: &Value) -> Result<String, String> {
    let obj = root
        .as_object()
        .ok_or_else(|| format!("{file}: default export must be defineContract(...)"))?;
    if obj.get("$ogKind").and_then(Value::as_str) != Some("server-contract") {
        return Err(format!(
            "{file}: default export must be created with defineContract(...) from '@origingame/engine/schema'"
        ));
    }

    let mut out = String::from(
        "// Generated server contract types from project.ts server.contract. Do not edit.\n",
    );
    out.push_str("declare module '@origingame/engine/server-client' {\n");

    render_rpc_section(
        file,
        obj,
        "queries",
        "query",
        "GeneratedServerQueries",
        &mut out,
    )?;
    render_rpc_section(
        file,
        obj,
        "mutations",
        "mutation",
        "GeneratedServerMutations",
        &mut out,
    )?;
    render_rpc_section(
        file,
        obj,
        "actions",
        "action",
        "GeneratedServerActions",
        &mut out,
    )?;
    render_notices_section(file, obj, &mut out)?;

    out.push_str("}\nexport {};\n");
    Ok(out)
}

fn render_rpc_section(
    file: &str,
    root: &serde_json::Map<String, Value>,
    field: &str,
    expected_kind: &str,
    interface_name: &str,
    out: &mut String,
) -> Result<(), String> {
    let Some(section) = root.get(field) else {
        return Ok(());
    };
    let map = section
        .as_object()
        .ok_or_else(|| format!("{file}: {field} must be an object"))?;
    if map.is_empty() {
        return Ok(());
    }
    out.push_str(&format!("  interface {interface_name} {{\n"));
    for (name, spec) in map {
        validate_method_name(file, field, name)?;
        let spec_obj = spec
            .as_object()
            .ok_or_else(|| format!("{file}: {field}.{name} must be a {expected_kind}(...) spec"))?;
        let rpc_kind = spec_obj.get("$ogRpc").and_then(Value::as_str);
        if rpc_kind != Some(expected_kind) {
            return Err(format!(
                "{file}: {field}.{name} must be declared with {expected_kind}(...), got {rpc_kind:?}"
            ));
        }
        let input = spec_obj
            .get("input")
            .ok_or_else(|| format!("{file}: {field}.{name} missing input schema"))?;
        let output = spec_obj
            .get("output")
            .ok_or_else(|| format!("{file}: {field}.{name} missing output schema"))?;
        let input_ts = render_schema(file, &format!("{field}.{name}.input"), input)?;
        let output_ts = render_schema(file, &format!("{field}.{name}.output"), output)?;
        let key = serde_json::to_string(name).expect("string escapes");
        out.push_str(&format!(
            "    readonly {key}: {{ readonly input: {input_ts}; readonly output: {output_ts} }};\n"
        ));
    }
    out.push_str("  }\n");
    Ok(())
}

fn render_notices_section(
    file: &str,
    root: &serde_json::Map<String, Value>,
    out: &mut String,
) -> Result<(), String> {
    let Some(section) = root.get("notices") else {
        return Ok(());
    };
    let map = section
        .as_object()
        .ok_or_else(|| format!("{file}: notices must be an object"))?;
    if map.is_empty() {
        return Ok(());
    }
    out.push_str("  interface GeneratedServerNotices {\n");
    for (name, spec) in map {
        validate_method_name(file, "notices", name)?;
        let spec_obj = spec
            .as_object()
            .ok_or_else(|| format!("{file}: notices.{name} must be a notice(...) spec"))?;
        if spec_obj.get("$ogNotice").and_then(Value::as_bool) != Some(true) {
            return Err(format!(
                "{file}: notices.{name} must be declared with notice(...)"
            ));
        }
        let payload = spec_obj
            .get("payload")
            .ok_or_else(|| format!("{file}: notices.{name} missing payload schema"))?;
        let payload_ts = render_schema(file, &format!("notices.{name}"), payload)?;
        let key = serde_json::to_string(name).expect("string escapes");
        out.push_str(&format!("    readonly {key}: {payload_ts};\n"));
    }
    out.push_str("  }\n");
    Ok(())
}

fn render_schema(file: &str, path: &str, node: &Value) -> Result<String, String> {
    let obj = node
        .as_object()
        .ok_or_else(|| format!("{file}: {path} must be a schema node from s.*"))?;
    let kind = obj
        .get("$ogSchema")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("{file}: {path} missing $ogSchema tag"))?;
    match kind {
        "bool" => Ok("boolean".into()),
        "i32" | "u32" | "int" | "f64" => Ok("number".into()),
        "str" => Ok("string".into()),
        "bytes" => Ok("Uint8Array".into()),
        "literal" => {
            let val = obj
                .get("value")
                .ok_or_else(|| format!("{file}: {path}: literal missing value"))?;
            match val {
                Value::Bool(b) => Ok(b.to_string()),
                Value::Number(n) => Ok(n.to_string()),
                Value::String(s) => Ok(serde_json::to_string(s).expect("string literal")),
                _ => Err(format!(
                    "{file}: {path}: literal value must be boolean, number or string"
                )),
            }
        }
        "enum" => {
            let values = obj
                .get("values")
                .and_then(Value::as_array)
                .ok_or_else(|| format!("{file}: {path}: enum missing values array"))?;
            if values.is_empty() {
                return Err(format!("{file}: {path}: enum must have at least one value"));
            }
            let mut parts = Vec::with_capacity(values.len());
            for v in values {
                let s = v
                    .as_str()
                    .ok_or_else(|| format!("{file}: {path}: enum values must be strings"))?;
                parts.push(serde_json::to_string(s).expect("enum string"));
            }
            Ok(format!("({})", parts.join(" | ")))
        }
        "optional" => {
            let inner = obj
                .get("inner")
                .ok_or_else(|| format!("{file}: {path}: optional missing inner"))?;
            let inner_ts = render_schema(file, path, inner)?;
            Ok(format!("({inner_ts} | undefined)"))
        }
        "nullable" => {
            let inner = obj
                .get("inner")
                .ok_or_else(|| format!("{file}: {path}: nullable missing inner"))?;
            let inner_ts = render_schema(file, path, inner)?;
            Ok(format!("({inner_ts} | null)"))
        }
        "array" => {
            let item = obj
                .get("item")
                .ok_or_else(|| format!("{file}: {path}: array missing item"))?;
            let item_ts = render_schema(file, &format!("{path}[]"), item)?;
            Ok(format!("readonly ({item_ts})[]"))
        }
        "record" => {
            let value = obj
                .get("value")
                .ok_or_else(|| format!("{file}: {path}: record missing value"))?;
            let value_ts = render_schema(file, &format!("{path}[*]"), value)?;
            Ok(format!("Readonly<Record<string, {value_ts}>>"))
        }
        "object" => {
            let fields = obj
                .get("fields")
                .and_then(Value::as_object)
                .ok_or_else(|| format!("{file}: {path}: object missing fields"))?;
            if fields.is_empty() {
                return Ok("Readonly<Record<string, never>>".into());
            }
            let mut parts = Vec::with_capacity(fields.len());
            for (k, v) in fields {
                let key = serde_json::to_string(k).expect("key");
                let is_optional = v
                    .as_object()
                    .and_then(|o| o.get("$ogSchema"))
                    .and_then(Value::as_str)
                    == Some("optional");
                if is_optional {
                    let inner = v
                        .as_object()
                        .and_then(|o| o.get("inner"))
                        .ok_or_else(|| format!("{file}: {path}.{k}: optional missing inner"))?;
                    let inner_ts = render_schema(file, &format!("{path}.{k}"), inner)?;
                    parts.push(format!("readonly {key}?: {inner_ts}"));
                } else {
                    let v_ts = render_schema(file, &format!("{path}.{k}"), v)?;
                    parts.push(format!("readonly {key}: {v_ts}"));
                }
            }
            Ok(format!("{{ {} }}", parts.join("; ")))
        }
        other => Err(format!("{file}: {path}: unknown schema kind {other:?}")),
    }
}

fn valid_sql_ident(name: &str) -> bool {
    let mut bytes = name.bytes();
    let Some(first) = bytes.next() else {
        return false;
    };
    (first.is_ascii_alphabetic() || first == b'_')
        && bytes.all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

fn validate_database(file: &str, root: &Value) -> Result<(), String> {
    let obj = root
        .as_object()
        .ok_or_else(|| format!("{file}: default export must be defineDatabase(...)"))?;
    if obj.get("$ogKind").and_then(Value::as_str) != Some("server-database") {
        return Err(format!(
            "{file}: default export must be created with defineDatabase(...) from '@origingame/engine/schema'"
        ));
    }
    let tables = obj
        .get("tables")
        .and_then(Value::as_object)
        .ok_or_else(|| format!("{file}: defineDatabase missing tables"))?;
    for (table_name, table_val) in tables {
        if !valid_sql_ident(table_name) || table_name.starts_with("_og_") {
            return Err(format!(
                "{file}: invalid table name {table_name:?} (must be SQL identifier and not start with '_og_')"
            ));
        }
        let table = table_val
            .as_object()
            .ok_or_else(|| format!("{file}: table {table_name} must be created with table(...)"))?;
        if table.get("$ogTable").and_then(Value::as_bool) != Some(true) {
            return Err(format!(
                "{file}: table {table_name} must be created with table(...)"
            ));
        }
        let columns = table
            .get("columns")
            .and_then(Value::as_object)
            .ok_or_else(|| format!("{file}: table {table_name} missing columns"))?;
        if columns.is_empty() {
            return Err(format!("{file}: table {table_name} has no columns"));
        }
        let mut pk_count = 0usize;
        let mut col_kinds = BTreeMap::<&str, &str>::new();
        for (col_name, col_val) in columns {
            if !valid_sql_ident(col_name) {
                return Err(format!(
                    "{file}: table {table_name}: invalid column name {col_name:?}"
                ));
            }
            let col = col_val.as_object().ok_or_else(|| {
                format!("{file}: table {table_name}.{col_name} must be a col.* definition")
            })?;
            let kind = col
                .get("$ogColumn")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    format!("{file}: table {table_name}.{col_name} missing $ogColumn")
                })?;
            if !matches!(
                kind,
                "id" | "bool" | "i32" | "u32" | "int" | "f64" | "str" | "bytes" | "json"
            ) {
                return Err(format!(
                    "{file}: table {table_name}.{col_name}: unknown column kind {kind:?}"
                ));
            }
            if col.get("primaryKey").and_then(Value::as_bool) == Some(true) {
                pk_count += 1;
                if col.get("optional").and_then(Value::as_bool) == Some(true) {
                    return Err(format!(
                        "{file}: table {table_name}.{col_name}: primary key cannot be optional"
                    ));
                }
                if matches!(kind, "bytes" | "json" | "bool" | "f64") {
                    return Err(format!(
                        "{file}: table {table_name}.{col_name}: primary key must be id, str, i32, u32 or int"
                    ));
                }
            }
            if kind == "json" {
                let schema = col.get("schema").ok_or_else(|| {
                    format!("{file}: table {table_name}.{col_name}: json column missing schema")
                })?;
                render_schema(file, &format!("{table_name}.{col_name}"), schema)?;
            }
            col_kinds.insert(col_name.as_str(), kind);
        }
        if pk_count != 1 {
            return Err(format!(
                "{file}: table {table_name} must declare exactly one primary key column (found {pk_count})"
            ));
        }
        if let Some(indexes) = table.get("indexes").and_then(Value::as_array) {
            let mut seen = BTreeSet::new();
            for idx_val in indexes {
                let idx = idx_val.as_object().ok_or_else(|| {
                    format!("{file}: table {table_name}: index must be created with index(...)")
                })?;
                if idx.get("$ogIndex").and_then(Value::as_bool) != Some(true) {
                    return Err(format!(
                        "{file}: table {table_name}: index must be created with index(...)"
                    ));
                }
                let name = idx
                    .get("name")
                    .and_then(Value::as_str)
                    .ok_or_else(|| format!("{file}: table {table_name}: index missing name"))?;
                if !valid_sql_ident(name) {
                    return Err(format!(
                        "{file}: table {table_name}: invalid index name {name:?}"
                    ));
                }
                if !seen.insert(name) {
                    return Err(format!(
                        "{file}: table {table_name}: duplicate index {name:?}"
                    ));
                }
                let fields = idx.get("fields").and_then(Value::as_array).ok_or_else(|| {
                    format!("{file}: table {table_name}: index {name} missing fields")
                })?;
                if fields.is_empty() {
                    return Err(format!(
                        "{file}: table {table_name}: index {name} must name at least one column"
                    ));
                }
                for f in fields {
                    let col_name = f.as_str().ok_or_else(|| {
                        format!("{file}: table {table_name}: index {name} field must be string")
                    })?;
                    let Some(&kind) = col_kinds.get(col_name) else {
                        return Err(format!(
                            "{file}: table {table_name}: index {name} references unknown column {col_name:?}"
                        ));
                    };
                    if matches!(kind, "bytes" | "json") {
                        return Err(format!(
                            "{file}: table {table_name}: index {name} cannot index {kind} column {col_name:?}"
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}
