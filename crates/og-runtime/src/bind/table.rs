//! Native reflected data tables. Load and structured replacement both install
//! rows atomically; stable handles are independent of row order and values.

use crate::engine::{Engine, engine, running};
use crate::host::codec::{Layout, RecordKind};
use crate::host::wire::{self, MissingRow, TableInfo, TableRowName, ToJson, WireValue};
use og_core::table::{Table, row_handle};
use og_ecs::World;
use serde_json::{Map, Value};
use std::cell::RefCell;
#[cfg(not(feature = "publish"))]
use std::collections::VecDeque;
use std::collections::{BTreeMap, BTreeSet};
#[cfg(not(feature = "publish"))]
use std::sync::Arc;

/// The column a TableRow field is declared with.
const COLUMN: &str = "TableRow";

/// One loaded table row with pre-encoded `WireValue` for zero-conversion `og_table_get`.
#[derive(Clone)]
struct LoadedRow {
    id: String,
    handle: u64,
    #[cfg(not(feature = "publish"))]
    value: Arc<Value>,
    wire: WireValue,
}

/// One loaded table.
#[derive(Clone)]
struct Loaded {
    schema: String,
    /// Its rows in file order: id, handle and values as the schema reads them.
    rows: Vec<LoadedRow>,
}

#[derive(Default, Clone)]
struct Tables {
    by_path: BTreeMap<String, Loaded>,
    /// Every loaded row by handle: its table and index, across all tables.
    by_handle: BTreeMap<u64, (String, usize)>,
    /// Tables currently inside `build`, guarding against cyclic bindings.
    loading: BTreeSet<String>,
}

/// Maximum number of probe table checkpoints retained (matches `presentation::KEPT`).
#[cfg(not(feature = "publish"))]
const CHECKPOINT_CAP: usize = 16;

/// og.table on one engine: the tables loaded into it and probe checkpoints.
#[derive(Default)]
pub(crate) struct ModuleState(
    RefCell<Tables>,
    #[cfg(not(feature = "publish"))] RefCell<VecDeque<(u64, Tables)>>,
);

fn asset_id(path: &str) -> String {
    og_bundle::runtime::asset_id(path).to_string()
}

/// The game component `schema` names.
fn component(eng: &Engine, schema: &str) -> Result<Layout, String> {
    let name = schema;
    match eng.state.borrow().layouts.get(name) {
        Some(l) if l.kind == RecordKind::Component => Ok(l.clone()),
        Some(l) => Err(format!(
            "'{name}' is a {}; a table's rows are read as a component",
            l.kind.as_str()
        )),
        None => Err(format!("'{name}' is not a component declared in this game")),
    }
}

/// Install a complete native snapshot, or leave the previously loaded table.
fn build(
    eng: &Engine,
    mut world: Option<&mut World>,
    path: &str,
    t: &Table,
    schema: &str,
) -> Result<TableInfo, String> {
    let id = asset_id(path);
    let layout = component(eng, schema)?;
    if t.schema.name != layout.schema {
        return Err(format!(
            "{id}: table declares {}, not {}",
            t.schema.name, layout.schema
        ));
    }
    let tables = &eng.modules.table.0;
    let inserted = tables.borrow_mut().loading.insert(id.clone());
    let same_layout = t.schema.layout_hash() == layout.schema().layout_hash();
    let rows_result = (|| -> Result<Vec<LoadedRow>, String> {
        let mut rows = Vec::with_capacity(t.rows.len());
        for (index, row) in t.rows.iter().enumerate() {
            let has_bindings = t.bindings.contains_key(&index);
            let canonical = if same_layout && !has_bindings {
                let value = layout.decode(&row.bytes);
                layout
                    .check_ranges(&value)
                    .map_err(|e| format!("{id}: row '{}': {e}", row.id))?;
                value
            } else {
                let mut value =
                    crate::world::assets::migrate(&t.schema, &row.bytes, &layout, &mut Vec::new());
                if let Some(fields) = t.bindings.get(&index) {
                    match world.as_deref_mut() {
                        Some(w) => {
                            crate::world::assets::bind_fields(eng, w, &layout, fields, &mut value)?
                        }
                        None => crate::world::assets::bind_fields(
                            eng,
                            &mut *eng.world()?,
                            &layout,
                            fields,
                            &mut value,
                        )?,
                    }
                }
                layout
                    .check_ranges(&value)
                    .map_err(|e| format!("{id}: row '{}': {e}", row.id))?;
                let bytes = layout
                    .encode(None, Some(&value))
                    .map_err(|e| format!("{id}: row '{}': {e}", row.id))?;
                layout.decode(&bytes)
            };
            rows.push(LoadedRow {
                id: row.id.clone(),
                handle: row_handle(&id, &row.id),
                #[cfg(not(feature = "publish"))]
                value: Arc::new(canonical.clone()),
                wire: WireValue::from(canonical),
            });
        }
        Ok(rows)
    })();
    if inserted {
        tables.borrow_mut().loading.remove(&id);
    }
    let rows = rows_result?;
    {
        // One handle names one row across every loaded table.
        let tb = tables.borrow();
        let mut mine: BTreeMap<u64, &str> = BTreeMap::new();
        for r in &rows {
            if let Some(other) = mine.insert(r.handle, &r.id) {
                return Err(format!(
                    "{id}: rows '{other}' and '{}' hash to one handle: rename one",
                    r.id
                ));
            }
            if let Some((p, i)) = tb.by_handle.get(&r.handle).filter(|(p, _)| *p != id) {
                let other = &tb.by_path[p].rows[*i].id;
                return Err(format!(
                    "{id}: row '{}' hashes to the handle of row '{other}' of {p}: rename one",
                    r.id
                ));
            }
        }
    }
    crate::bind::i18n::base_strings(eng, &t.locale, &t.strings)?;
    let mut tb = tables.borrow_mut();
    if let Some(old) = tb.by_path.remove(&id) {
        for r in &old.rows {
            tb.by_handle.remove(&r.handle);
        }
    }
    for (i, r) in rows.iter().enumerate() {
        tb.by_handle.insert(r.handle, (id.clone(), i));
    }
    let info = TableInfo {
        path: id.clone(),
        schema: layout.schema.clone(),
        locale: t.locale.clone(),
        rows: rows.iter().map(|r| r.id.clone()).collect(),
    };
    tb.by_path.insert(
        id,
        Loaded {
            schema: layout.schema,
            rows,
        },
    );
    Ok(info)
}

/// The rows of the table at `path`, loaded now unless it is, by their handles.
pub(crate) fn typed_rows<T: wire::FromPacked + Default>(
    eng: &Engine,
    path: &str,
    schema: &str,
) -> Result<Vec<(u64, T)>, String> {
    let id = asset_id(path);
    if !eng.modules.table.0.borrow().by_path.contains_key(&id) {
        og_table_load(eng.id, path.into(), schema.into())?;
    }
    let layout = component(eng, schema)?;
    let tb = eng.modules.table.0.borrow();
    let t = &tb.by_path[&id];
    if t.schema != layout.schema {
        return Err(format!(
            "the table {id} holds {} rows, not {schema}",
            t.schema
        ));
    }
    (t.rows.iter())
        .map(|r| {
            let bytes = layout.encode(None, Some(&r.wire.to_json()))?;
            Ok((r.handle, layout.read::<T>(&bytes)?))
        })
        .collect()
}

/// Resolves a cooked `TableRow` content binding for a scene or prefab,
/// auto-loading the table once by its declared component schema if it has not
/// been loaded yet, and verifying the referenced row exists.
pub(crate) fn bind_row(
    eng: &Engine,
    world: &mut World,
    path: &str,
    row: &str,
) -> Result<u64, String> {
    let id = asset_id(path);
    {
        let tb = eng.modules.table.0.borrow();
        if let Some(loaded) = tb.by_path.get(&id) {
            return loaded
                .rows
                .iter()
                .find(|r| r.id == row)
                .map(|r| r.handle)
                .ok_or_else(|| format!("the table {id} has no row '{row}'"));
        }
        if tb.loading.contains(&id) {
            return Ok(row_handle(&id, row));
        }
    }
    let table = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(&id)?;
        bundle
            .table(&id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    build(eng, Some(world), &id, &table, &table.schema.name).map_err(|e| {
        if e.starts_with(&format!("{id}:")) {
            e
        } else {
            format!("{id}: {e}")
        }
    })?;
    let tb = eng.modules.table.0.borrow();
    tb.by_path
        .get(&id)
        .and_then(|loaded| loaded.rows.iter().find(|r| r.id == row).map(|r| r.handle))
        .ok_or_else(|| format!("the table {id} has no row '{row}'"))
}

pub fn og_table_load(world: u32, path: String, schema: String) -> Result<TableInfo, String> {
    let eng = engine(world)?;
    let id = asset_id(&path);
    let table = {
        let assets = eng.assets.borrow();
        let (bytes, bundle) = assets.blob(&id)?;
        bundle
            .table(&id, bytes.bytes())
            .map_err(|e| e.to_string())?
    };
    build(&eng, None, &id, &table, &schema)
}

pub fn og_table_replace(
    world: u32,
    path: String,
    data: &[u8],
    schema: String,
) -> Result<TableInfo, String> {
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Input {
        locale: Option<String>,
        #[serde(default)]
        strings: BTreeMap<String, String>,
        rows: Vec<InputRow>,
    }
    #[derive(serde::Deserialize)]
    #[serde(deny_unknown_fields)]
    struct InputRow {
        id: String,
        values: Map<String, Value>,
    }
    let val = wire::decode::<WireValue>(Some(data), "data")?;
    let input: Input = serde_json::from_value(val.to_json()).map_err(|e| e.to_string())?;
    let eng = engine(world)?;
    let layout = component(&eng, &schema)?;
    let locale = input.locale.unwrap_or_else(|| "en".into());
    if locale.is_empty() {
        return Err("a table locale must be nonempty".into());
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut rows = Vec::new();
    for row in input.rows {
        if row.id.is_empty() || !seen.insert(row.id.clone()) {
            return Err("empty or duplicate row ID".into());
        }
        for name in row.values.keys() {
            if layout
                .fields
                .iter()
                .find(|f| &f.name == name)
                .is_none_or(|f| f.readonly)
            {
                return Err(format!(
                    "{path}: row '{}': field '{name}' is unknown or read-only",
                    row.id
                ));
            }
        }
        let value = Value::Object(row.values);
        layout
            .check_ranges(&value)
            .map_err(|e| format!("{path}: row '{}': {e}", row.id))?;
        let bytes = layout
            .encode(None, Some(&value))
            .map_err(|e| format!("{path}: row '{}': {e}", row.id))?;
        rows.push(og_core::table::Row { id: row.id, bytes });
    }
    let table = Table {
        schema: layout.schema(),
        locale,
        rows,
        strings: input.strings,
        bindings: Default::default(),
    };
    build(&eng, None, &path, &table, &schema)
}

/// The loaded row `handle`: its table's path and index.
fn find(eng: &Engine, handle: f64) -> Result<(String, usize), String> {
    eng.modules
        .table
        .0
        .borrow()
        .by_handle
        .get(&(handle as u64))
        .cloned()
        .ok_or_else(|| format!("no loaded table has the row {handle}"))
}

pub fn og_table_row(world: u32, table: String, id: String) -> Result<f64, String> {
    let eng = engine(world)?;
    let tb = eng.modules.table.0.borrow();
    let path = asset_id(&table);
    let t = tb
        .by_path
        .get(&path)
        .ok_or_else(|| format!("the table {path} is not loaded"))?;
    t.rows
        .iter()
        .find(|r| r.id == id)
        .map(|r| r.handle as f64)
        .ok_or_else(|| format!("the table {path} has no row '{id}'"))
}

pub fn og_table_rows(world: u32, table: String) -> Result<Vec<f64>, String> {
    let eng = engine(world)?;
    let tb = eng.modules.table.0.borrow();
    let path = asset_id(&table);
    let t = tb
        .by_path
        .get(&path)
        .ok_or_else(|| format!("the table {path} is not loaded"))?;
    Ok(t.rows.iter().map(|r| r.handle as f64).collect())
}

pub fn og_table_get(world: u32, row: f64, schema: String) -> Result<WireValue, String> {
    let eng = engine(world)?;
    let (path, i) = find(&eng, row)?;
    let name = component(&eng, &schema)?.schema;
    let tb = eng.modules.table.0.borrow();
    let t = &tb.by_path[&path];
    if t.schema != name {
        return Err(format!(
            "the table {path} was loaded as {}, not {name}",
            t.schema
        ));
    }
    Ok(t.rows[i].wire.clone())
}

pub fn og_table_name(world: u32, row: f64) -> Result<TableRowName, String> {
    let eng = engine(world)?;
    let (path, i) = find(&eng, row)?;
    let tb = eng.modules.table.0.borrow();
    let t = &tb.by_path[&path];
    Ok(TableRowName {
        id: t.rows[i].id.clone(),
        schema: t.schema.clone(),
        table: path.clone(),
    })
}

/// Every TableRow a component or resource field holds that no loaded
/// table has: outside a system every record's, inside one the records it
/// reads (the others are not its to see).
pub fn og_table_missing(world: u32) -> Vec<MissingRow> {
    (|| -> Result<Vec<MissingRow>, String> {
        let eng = engine(world)?;
        let layouts: Vec<Layout> = eng
            .state
            .borrow()
            .layouts
            .values()
            .filter(|l| l.kind != RecordKind::Event && l.fields.iter().any(|f| f.column == COLUMN))
            .cloned()
            .collect();
        let known = |h: u64| eng.modules.table.0.borrow().by_handle.contains_key(&h);
        let mut out = Vec::new();
        let mut look = |entity: u64, l: &Layout, bytes: &[u8]| {
            for (i, f) in l
                .fields
                .iter()
                .enumerate()
                .filter(|(_, f)| f.column == COLUMN)
            {
                let at = l.offset(i);
                let b = &bytes[at..at + f.ty.size()];
                let handles: Vec<u64> = if f.ty.is_list() {
                    og_core::list_elements(f.ty, b)
                        .map(|e| u64::from_le_bytes(e[..8].try_into().expect("8 bytes")))
                        .collect()
                } else {
                    vec![u64::from_le_bytes(b[..8].try_into().expect("8 bytes"))]
                };
                for h in handles.into_iter().filter(|h| *h != 0 && !known(*h)) {
                    out.push(MissingRow {
                        entity,
                        record: l.schema.clone(),
                        field: f.name.clone(),
                        row: h,
                    });
                }
            }
        };
        let q = |name: &str| og_ecs::QueryDesc {
            read: vec![name.to_string()],
            ..Default::default()
        };
        // SAFETY: the frame is published while its system runs.
        match running(world).map(|f| unsafe { f.ctx() }) {
            Some(ctx) => {
                for l in &layouts {
                    let Ok(id) = ctx.id_by_name(&l.schema) else {
                        continue;
                    };
                    if l.kind == RecordKind::Resource {
                        if let Ok(bytes) = ctx.resource_bytes(id) {
                            look(0, l, &bytes);
                        }
                        continue;
                    }
                    let Ok(it) = ctx.query_with(&q(&l.schema)) else {
                        continue;
                    };
                    for e in it.flat_map(|a| a.entities().to_vec()) {
                        if let Ok(bytes) = ctx.get_bytes(e, id) {
                            look(e.to_bits(), l, &bytes);
                        }
                    }
                }
            }
            None => {
                let w = eng.world_ref()?;
                for l in &layouts {
                    let Ok(id) = w.id_by_name(&l.schema) else {
                        continue;
                    };
                    if l.kind == RecordKind::Resource {
                        if let Ok(bytes) = w.resource_bytes(id) {
                            look(0, l, &bytes);
                        }
                        continue;
                    }
                    let Ok(it) = w.query(&q(&l.schema)) else {
                        continue;
                    };
                    for e in it.flat_map(|a| a.entities().to_vec()) {
                        if let Ok(bytes) = w.get_bytes(e, id) {
                            look(e.to_bits(), l, &bytes);
                        }
                    }
                }
            }
        }
        out.sort_by(|a, b| {
            (a.entity, &a.record, &a.field, a.row).cmp(&(b.entity, &b.record, &b.field, b.row))
        });
        Ok(out)
    })()
    .unwrap_or_default()
}

/// Snapshot the currently loaded runtime tables under checkpoint `id`.
#[cfg(not(feature = "publish"))]
pub(crate) fn checkpoint(eng: &Engine, id: u64) {
    if id == 0 {
        return;
    }
    let snap = eng.modules.table.0.borrow().clone();
    let mut ring = eng.modules.table.1.borrow_mut();
    if let Some(existing) = ring.iter_mut().find(|(k, _)| *k == id) {
        existing.1 = snap;
        return;
    }
    ring.push_back((id, snap));
    while ring.len() > CHECKPOINT_CAP {
        ring.pop_front();
    }
}

/// Restore runtime tables from checkpoint `id` without consuming it (supports repeated loops).
#[cfg(not(feature = "publish"))]
pub(crate) fn restore(eng: &Engine, id: u64) {
    if id == 0 {
        return;
    }
    let found = eng
        .modules
        .table
        .1
        .borrow()
        .iter()
        .find(|(k, _)| *k == id)
        .map(|(_, snap)| snap.clone());
    if let Some(snap) = found {
        *eng.modules.table.0.borrow_mut() = snap;
    }
}

#[cfg(not(feature = "publish"))]
fn project_row_fields(value: &Value, fields: Option<&[String]>) -> Value {
    let Some(mask) = fields else {
        return value.clone();
    };
    let Some(obj) = value.as_object() else {
        return value.clone();
    };
    let mut out = Map::new();
    for key in mask {
        if let Some(v) = obj.get(key) {
            out.insert(key.clone(), v.clone());
        }
    }
    Value::Object(out)
}

#[cfg(not(feature = "publish"))]
pub(crate) fn probe_tables(eng: &Engine) -> og_probe::protocol::TablesResult {
    use og_probe::protocol::{TableFieldMeta, TableSummary, TablesResult};

    let tb = eng.modules.table.0.borrow();
    let state = eng.state.borrow();
    let mut tables = Vec::with_capacity(tb.by_path.len());
    for (path, loaded) in &tb.by_path {
        let fields = state
            .layouts
            .get(&loaded.schema)
            .map(|layout| {
                layout
                    .fields
                    .iter()
                    .map(|f| TableFieldMeta {
                        name: f.name.clone(),
                        kind: f.column.clone(),
                        min: f.min,
                        max: f.max,
                        step: f.step,
                        tunable: f.tunable,
                        unit: f.unit.clone(),
                        variants: f.variants.clone(),
                        list: f.ty.list_of().map(|(_, n)| n as u32),
                    })
                    .collect()
            })
            .unwrap_or_default();
        tables.push(TableSummary {
            path: path.clone(),
            schema: loaded.schema.clone(),
            row_count: loaded.rows.len(),
            rows: loaded.rows.iter().map(|r| r.id.clone()).collect(),
            fields,
        });
    }
    TablesResult { tables }
}

#[cfg(not(feature = "publish"))]
pub(crate) fn probe_table_get(
    eng: &Engine,
    params: &og_probe::protocol::TableGetParams,
) -> Result<og_probe::protocol::TableGetResult, String> {
    use og_probe::protocol::{TableGetResult, TableRowEntry};

    let id = asset_id(&params.table);
    let tb = eng.modules.table.0.borrow();
    let loaded = tb
        .by_path
        .get(&id)
        .ok_or_else(|| format!("table '{id}' is not loaded"))?;
    let mask = params.fields.as_deref();
    if let Some(row_id) = params.row.as_deref() {
        let row = loaded
            .rows
            .iter()
            .find(|r| r.id == row_id)
            .ok_or_else(|| format!("table '{id}' has no row '{row_id}'"))?;
        return Ok(TableGetResult {
            table: id,
            schema: loaded.schema.clone(),
            row: Some(TableRowEntry {
                id: row.id.clone(),
                handle: row.handle,
                values: project_row_fields(&row.value, mask),
            }),
            rows: Vec::new(),
            next_cursor: None,
        });
    }
    let start = params.cursor.unwrap_or(0) as usize;
    let limit = params.limit.unwrap_or(128).clamp(1, 1024) as usize;
    let end = loaded.rows.len().min(start.saturating_add(limit));
    let rows = if start >= loaded.rows.len() {
        Vec::new()
    } else {
        loaded.rows[start..end]
            .iter()
            .map(|r| TableRowEntry {
                id: r.id.clone(),
                handle: r.handle,
                values: project_row_fields(&r.value, mask),
            })
            .collect()
    };
    let next_cursor = (end < loaded.rows.len()).then_some(end as u32);
    Ok(TableGetResult {
        table: id,
        schema: loaded.schema.clone(),
        row: None,
        rows,
        next_cursor,
    })
}

#[cfg(not(feature = "publish"))]
pub(crate) fn probe_table_patch(
    eng: &Engine,
    params: &og_probe::protocol::TablePatchParams,
) -> Result<og_probe::protocol::TablePatchResult, String> {
    use og_probe::protocol::TablePatchResult;

    let id = asset_id(&params.table);
    let (schema_name, row_index, handle, current) = {
        let tb = eng.modules.table.0.borrow();
        let loaded = tb
            .by_path
            .get(&id)
            .ok_or_else(|| format!("table '{id}' is not loaded"))?;
        let (idx, row) = loaded
            .rows
            .iter()
            .enumerate()
            .find(|(_, r)| r.id == params.row)
            .ok_or_else(|| format!("table '{id}' has no row '{}'", params.row))?;
        (loaded.schema.clone(), idx, row.handle, row.value.clone())
    };
    let layout = component(eng, &schema_name)?;
    let mut merged = current
        .as_object()
        .cloned()
        .ok_or_else(|| format!("{id}: row '{}' is not an object", params.row))?;
    for (k, v) in &params.values {
        if !layout.fields.iter().any(|f| f.name == *k) {
            return Err(format!(
                "{id}: row '{}': schema '{schema_name}' has no field '{k}'",
                params.row
            ));
        }
        merged.insert(k.clone(), v.clone());
    }
    let merged_val = Value::Object(merged);
    layout
        .check_ranges(&merged_val)
        .map_err(|e| format!("{id}: row '{}': {e}", params.row))?;
    let bytes = layout
        .encode(None, Some(&merged_val))
        .map_err(|e| format!("{id}: row '{}': {e}", params.row))?;
    let canonical_val = layout.decode(&bytes);
    let canonical_wire = WireValue::from(canonical_val.clone());
    let canonical = Arc::new(canonical_val);
    let mut tb = eng.modules.table.0.borrow_mut();
    let loaded = tb
        .by_path
        .get_mut(&id)
        .ok_or_else(|| format!("table '{id}' was unloaded"))?;
    let slot = loaded
        .rows
        .get_mut(row_index)
        .ok_or_else(|| format!("table '{id}' row '{}' moved", params.row))?;
    slot.value = canonical.clone();
    slot.wire = canonical_wire;
    Ok(TablePatchResult {
        ok: true,
        table: id,
        row: params.row.clone(),
        handle,
        values: (*canonical).clone(),
    })
}
