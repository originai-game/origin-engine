use super::*;

/// `og_engine_write_resource`.
pub fn write_resource(world: u32, resource: &str, value: &[u8]) -> Result<(), String> {
    use crate::host::wire::{self, ToJson, WireValue};
    let v = wire::decode::<WireValue>(Some(value), "value")?.to_json();
    write_resource_value(world, resource, &v)
}

/// Writes the fields `value` names into a resource (the others keep
/// theirs): through the running system's context, which refuses a
/// resource it did not declare among its writes, or straight into the
/// world outside systems.
pub(crate) fn write_resource_value(
    world: u32,
    resource: &str,
    value: &Value,
) -> Result<(), String> {
    if let Some(f) = running(world) {
        return (|| {
            let eng = engine(world)?;
            let (layout, id) = {
                let st = eng.state.borrow();
                let layout = st
                    .layouts
                    .get(resource)
                    .filter(|l| l.kind == RecordKind::Resource)
                    .ok_or_else(|| format!("'{resource}' is not a registered resource"))?
                    .clone();
                let id = st
                    .id_by_name
                    .get(resource)
                    .copied()
                    .ok_or_else(|| format!("'{resource}' is not registered with this world"))?;
                (layout, id)
            };
            if let Some(field) = layout
                .fields
                .iter()
                .find(|fl| fl.readonly && value.get(&fl.name).is_some())
            {
                return Err(format!("{resource}.{} is read only", field.name));
            }
            let declared = eng.state.borrow().systems[f.system]
                .writes
                .iter()
                .any(|w| w == resource);
            if !declared {
                return Err(super::api::undeclared(&eng, f.system, "write", resource));
            }
            // SAFETY: the frame is published while its system runs.
            let ctx = unsafe { f.ctx() };
            let current = ctx.resource_bytes(id).map_err(err)?;
            let bytes = layout.encode(Some(&current), Some(value))?;
            ctx.set_resource_bytes(id, &bytes).map_err(err)
        })();
    }
    (|| {
        let eng = engine(world)?;
        let st = eng.state.borrow();
        let layout = st
            .layouts
            .get(resource)
            .filter(|l| l.kind == RecordKind::Resource)
            .ok_or_else(|| format!("'{resource}' is not a registered resource"))?
            .clone();
        drop(st);
        if let Some(f) = layout
            .fields
            .iter()
            .find(|f| f.readonly && value.get(&f.name).is_some())
        {
            return Err(format!("{resource}.{} is read only", f.name));
        }
        let mut w = eng.world()?;
        crate::engine::lazy::ensure(&eng, &mut w, resource)?;
        let id = w.id_by_name(resource).map_err(err)?;
        let current = w.resource_bytes(id).map_err(err)?;
        let bytes = layout.encode(Some(&current), Some(value))?;
        w.insert_resource_bytes(id, &bytes).map_err(err)
    })()
}

// ── resources as bytes (the runtime's typed handles) ────────────────────────

thread_local! {
    /// Moves whenever a world's layouts may have changed (an engine
    /// assembled, a reload swapped in): what a resource's bytes were made
    /// with travels beside them, so a handle never reads or writes them
    /// with a layout that no longer holds.
    static LAYOUT_EPOCH: Cell<u32> = const { Cell::new(1) };
}

pub(crate) fn bump_layout_epoch() {
    LAYOUT_EPOCH.with(|e| e.set(e.get().wrapping_add(1).max(1)));
}

pub(crate) fn layout_epoch() -> u32 {
    LAYOUT_EPOCH.with(Cell::get)
}

/// Resources whose handle is computed rather than their packed record.
fn computed_resource(name: &str) -> bool {
    name == Time::NAME || name == Rng::NAME
}

fn kind_name(f: &super::codec::FieldLayout) -> &'static str {
    use super::codec::Kind;
    match f.kind {
        Kind::F32 => "f32",
        Kind::F64 => "f64",
        Kind::U32 => "u32",
        Kind::I32 => "i32",
        Kind::Bool => "bool",
        Kind::Vector2 => "Vector2",
        Kind::Vector3 => "Vector3",
        Kind::Quaternion => "Quaternion",
        Kind::Color => "Color",
        Kind::Matrix4 => "Matrix4",
        Kind::Entity | Kind::Geometry | Kind::Material | Kind::Asset | Kind::Sound => "handle",
        Kind::Str => "str",
        Kind::Enum => "enum",
        Kind::Ease => "ease",
    }
}

/// A record's packed layout as the runtime's typed readers take it:
/// `{ name, kind, offset, size, readonly }` per field, in packed order.
fn layout_fields(layout: &Layout) -> (Vec<og_api::wire::PackedLayoutField>, u32) {
    let mut offset = 0;
    let fields = layout
        .fields
        .iter()
        .map(|f| {
            let size = f.ty.size() as u32;
            let mut v = og_api::wire::PackedLayoutField {
                name: f.name.clone(),
                kind: kind_name(f).into(),
                offset,
                size,
                readonly: f.readonly,
                element: None,
                capacity: None,
                variants: (!f.variants.is_empty()).then(|| f.variants.clone()),
            };
            // A list: its element's kind and its capacity in elements;
            // the count lane comes first, each lane the element's size.
            if let Some((_, capacity)) = f.ty.list_of() {
                v.kind = "list".into();
                v.element = Some(kind_name(f).into());
                v.capacity = Some(capacity as u32);
            }
            offset += size;
            v
        })
        .collect();
    (fields, offset)
}

/// `og_engine_resource_layout`.
pub fn resource_layout(world: u32, resource: &str) -> Result<og_api::wire::ResourceLayout, String> {
    (|| {
        if computed_resource(resource) {
            return Err(format!("'{resource}' is read through its JSON value"));
        }
        let eng = engine(world)?;
        let st = eng.state.borrow();
        let layout = st
            .layouts
            .get(resource)
            .filter(|l| l.kind == RecordKind::Resource)
            .ok_or_else(|| format!("'{resource}' is not a registered resource"))?;
        let (fields, size) = layout_fields(layout);
        Ok(og_api::wire::ResourceLayout {
            epoch: layout_epoch(),
            size,
            fields,
        })
    })()
}

/// `og_engine_component_layout`: a component's packed layout and its
/// number in this world, its fields in the order `world.get` answers them
/// (by name). Asking registers nothing.
pub fn component_layout(
    world: u32,
    component: &str,
) -> Result<og_api::wire::ComponentLayout, String> {
    (|| {
        let eng = engine(world)?;
        let st = eng.state.borrow();
        let layout = st
            .layouts
            .get(component)
            .filter(|l| l.kind == RecordKind::Component)
            .ok_or_else(|| format!("'{component}' is not a registered component"))?;
        let id = st
            .id_by_name
            .get(component)
            .map(|id| id.index() as usize)
            .ok_or_else(|| format!("'{component}' is not registered with this world"))?;
        let (mut fields, size) = layout_fields(layout);
        fields.sort_by(|a, b| a.name.cmp(&b.name));
        Ok(og_api::wire::ComponentLayout {
            epoch: layout_epoch(),
            id: id as u32,
            size,
            fields,
        })
    })()
}

/// The id of resource `name` in the world `eng` runs (through the running
/// system's context while one runs). Outside systems a lazy resource
/// (crate::engine::lazy) is registered by its first write.
fn resource_id(eng: &Engine, name: &str) -> Result<SchemaId, String> {
    if let Some(f) = running(eng.id) {
        // SAFETY: the frame is published while its system runs.
        return unsafe { f.ctx() }.id_by_name(name).map_err(err);
    }
    if crate::engine::lazy::is_deferred(eng, name)
        && eng.world_ref().is_ok_and(|w| w.id_by_name(name).is_err())
    {
        let mut world = eng.world()?;
        crate::engine::lazy::ensure(eng, &mut world, name)?;
        return world.id_by_name(name).map_err(err);
    }
    eng.world_ref()?.id_by_name(name).map_err(err)
}

/// A lazy resource no game has named yet, read outside systems: its
/// profile's default, without registering it (reading leaves the hash alone).
fn unregistered_default(eng: &Engine, name: &str) -> Option<Vec<u8>> {
    if running(eng.id).is_some() || !crate::engine::lazy::is_deferred(eng, name) {
        return None;
    }
    if eng.world_ref().ok()?.id_by_name(name).is_ok() {
        return None;
    }
    let st = eng.state.borrow();
    let initial = crate::engine::initial(st.profile, name);
    st.layouts.get(name)?.encode(None, initial.as_ref()).ok()
}

/// `og_engine_read_resource`: a packed memory copy, its write clock and
/// its layout epoch; no bytes when `since` is still the resource's clock
/// (the reader's copy is current: a large resource read by every system
/// of a tick is not copied again while none of them wrote it).
pub fn read_resource(
    world: u32,
    resource: &str,
    since: f64,
) -> Result<og_api::wire::ResourceCopy, String> {
    if computed_resource(resource) {
        return Err(format!("'{resource}' is a computed resource"));
    }
    let eng = engine(world)?;
    // A lazy resource no game has named: its default, which no write moves (clock 0).
    if let Some(bytes) = unregistered_default(&eng, resource) {
        return Ok(og_api::wire::ResourceCopy {
            epoch: layout_epoch(),
            written: Some(0.0),
            bytes,
        });
    }
    let id = resource_id(&eng, resource)?;
    let running = running(world);
    let written = match running {
        // SAFETY: The frame is published while its system runs; `resource_written` checks declared access.
        Some(f) => unsafe { f.ctx() }.resource_written(id).map_err(err)?,
        None => eng.world_ref()?.resource_written(id),
    }
    .map_or(0.0, |w| w as f64);
    let bytes = if since != 0.0 && since == written {
        Vec::new()
    } else {
        match running {
            // SAFETY: as above.
            Some(f) => unsafe { f.ctx() }.resource_bytes(id).map_err(err)?,
            None => eng.world_ref()?.resource_bytes(id).map_err(err)?,
        }
    };
    Ok(og_api::wire::ResourceCopy {
        epoch: layout_epoch(),
        written: Some(written),
        bytes,
    })
}

/// `og_engine_write_resource_bytes`.
pub fn write_resource_bytes(world: u32, resource: &str, bytes: &[u8]) -> Result<(), String> {
    let copy: og_api::wire::ResourceCopy = og_api::wire::decode(Some(bytes), "copy")?;
    let record = copy.bytes.as_slice();
    if copy.epoch != layout_epoch() {
        return Err(format!(
            "'{resource}' was read with a layout that no longer holds (a reload or a new engine): take world.resource({resource}) again"
        ));
    }
    let eng = engine(world)?;
    let id = resource_id(&eng, resource)?;
    // Read-only fields keep the engine's value whatever the bytes say.
    let readonly: Vec<(usize, usize)> = {
        let st = eng.state.borrow();
        let layout = st
            .layouts
            .get(resource)
            .filter(|l| l.kind == RecordKind::Resource && !computed_resource(resource))
            .ok_or_else(|| format!("'{resource}' is not a registered resource"))?;
        if layout.size() != record.len() {
            return Err(format!(
                "'{resource}' is {} bytes packed, got {}",
                layout.size(),
                record.len()
            ));
        }
        let mut at = 0;
        let mut out = Vec::new();
        for f in layout.fields.iter() {
            let n = f.ty.size();
            if f.readonly {
                out.push((at, n));
            }
            at += n;
        }
        out
    };
    let patched = |current: Vec<u8>| -> Vec<u8> {
        let mut b = record.to_vec();
        for (at, n) in &readonly {
            b[*at..at + n].copy_from_slice(&current[*at..at + n]);
        }
        b
    };
    if let Some(f) = running(world) {
        let declared = eng.state.borrow().systems[f.system]
            .writes
            .iter()
            .any(|w| w == resource);
        if !declared {
            return Err(super::api::undeclared(&eng, f.system, "write", resource));
        }
        // SAFETY: the frame is published while its system runs.
        let ctx = unsafe { f.ctx() };
        let b = if readonly.is_empty() {
            record.to_vec()
        } else {
            patched(ctx.resource_bytes(id).map_err(err)?)
        };
        return ctx.set_resource_bytes(id, &b).map_err(err);
    }
    let mut w = eng.world()?;
    let b = if readonly.is_empty() {
        record.to_vec()
    } else {
        patched(w.resource_bytes(id).map_err(err)?)
    };
    w.insert_resource_bytes(id, &b).map_err(err)
}

// ── views ───────────────────────────────────────────────────────────────────

/// The columns of component `component` (its schema id index, what
/// `og_engine_component_id` answers) in view `view`, in field order, or why
/// not. A running system's view borrows them here, the first time they are
/// asked for, and holds them until the system returns.
pub fn view_columns(view: u32, component: u32) -> Result<Vec<ColumnPtr>, String> {
    HANDLES.with(|t| {
        let mut t = t.borrow_mut();
        let t = &mut *t;
        let stale = "stale view: views last for the system call (or, outside systems, until the next structural change) they were handed out in";
        let (engine_id, rec) = t.views.get_mut(view).ok_or(stale)?;
        let cols: Vec<ColumnPtr> = rec
            .columns
            .iter()
            .filter(|(c, _)| *c == component)
            .map(|(_, p)| *p)
            .collect();
        if !cols.is_empty() {
            return Ok(cols);
        }
        let eng = engine(*engine_id)?;
        let st = eng.state.borrow();
        let name = st
            .names_by_id
            .get(component as usize)
            .map_or("an unregistered component", String::as_str);
        // The columns the view may borrow: its system's declared ones of
        // this component, from the frame's ActiveViewTable (zero 'static transmute).
        let lazy = rec.lazy.and_then(|(system, arch)| {
            let frame = running(*engine_id).filter(|f| f.system == system)?;
            frame.views.borrow().get(arch)?;
            Some((&st.systems[system].columns, frame, arch))
        });
        let wanted = |c: &&QueryColumn| c.component == component;
        if !lazy.as_ref().is_some_and(|(specs, ..)| specs.iter().any(|c| wanted(&c))) {
            if rec.lazy.is_some() && lazy.is_none() {
                return Err(stale.into());
            }
            let (start, n) = rec.types;
            let types = &t.view_types[start as usize..(start + n) as usize];
            return Err(if types.contains(&component) {
                format!("'{name}' is not among the reads or writes this view was made with")
            } else {
                format!("this archetype has no '{name}'")
            });
        }
        let Some((specs, frame, arch_slot)) = lazy else {
            return Err(stale.into());
        };
        let mut out = Vec::new();
        let mut active = frame.views.borrow_mut();
        // SAFETY: the frame is published while its system runs.
        let ctx = unsafe { frame.ctx() };
        let req: Vec<(og_ecs::FieldRef, bool)> = specs
            .iter()
            .filter(wanted)
            .map(|c| (c.field, c.writable))
            .collect();
        let entries = active
            .borrow_columns_batch(ctx, arch_slot, component, &req)
            .map_err(|e| taken(e, name))?;
        for entry in entries {
            let ptr = ColumnPtr {
                ptr: entry.ptr,
                len: entry.len,
                writable: entry.writable,
            };
            out.push(ptr);
            rec.columns.push((component, ptr));
        }
        Ok(out)
    })
}

/// `og_engine_view_add_scaled`: `target += source * scale` over the rows of
/// view `view` (those its change filters pass, else every row), in the
/// columns [`view_columns`] hands out, the fields by their place in its
/// answer. Each f32 element is computed in f64 and rounded once, as
/// JavaScript computes `t[i] += s[i] * scale` over a Float32Array, so the
/// two give the same bits.
pub fn view_add_scaled(
    view: u32,
    target: u32,
    target_field: u32,
    source: u32,
    source_field: u32,
    scale: f64,
) -> Result<(), String> {
    let column = |component, field: u32| -> Result<ColumnPtr, String> {
        view_columns(view, component)?
            .get(field as usize)
            .copied()
            .ok_or_else(|| format!("the component has no field {field}"))
    };
    let t = column(target, target_field)?;
    let s = column(source, source_field)?;
    if !t.writable {
        return Err(
            "the target is read-only: declare its component among the system's writes".into(),
        );
    }
    if t.len != s.len {
        return Err("the target and source fields are of different widths".into());
    }
    let (engine_id, count, rows) = HANDLES
        .with(|h| {
            h.borrow()
                .views
                .get(view)
                .map(|(e, r)| (*e, r.count as usize, r.rows.clone()))
        })
        .ok_or("stale view")?;
    {
        let eng = engine(engine_id)?;
        let st = eng.state.borrow();
        let check_f32 = |component: u32, field: u32| -> Result<(), String> {
            let name = st
                .names_by_id
                .get(component as usize)
                .ok_or_else(|| format!("unregistered component {component}"))?;
            let layout = st
                .layouts
                .get(name)
                .ok_or_else(|| format!("missing layout for '{name}'"))?;
            let f = layout
                .fields
                .get(field as usize)
                .ok_or_else(|| format!("'{name}' has no field {field}"))?;
            if !matches!(
                f.ty,
                og_core::reflect::FieldType::F32
                    | og_core::reflect::FieldType::Vec2
                    | og_core::reflect::FieldType::Vec3
                    | og_core::reflect::FieldType::Vec4
                    | og_core::reflect::FieldType::Quat
                    | og_core::reflect::FieldType::Mat4
            ) {
                return Err(format!(
                    "'{}.{}' has type {}, expected an f32-backed field",
                    name,
                    f.name,
                    f.ty.name()
                ));
            }
            Ok(())
        };
        check_f32(target, target_field)?;
        check_f32(source, source_field)?;
    }
    if count == 0 {
        return Ok(());
    }
    let width = t.len / 4 / count;
    if width == 0 || width * 4 * count != t.len {
        return Err("the fields are not f32 columns of this view".into());
    }
    let align = std::mem::align_of::<f32>();
    if !(t.ptr as usize).is_multiple_of(align) || !(s.ptr as usize).is_multiple_of(align) {
        return Err("column pointer is not aligned to f32".into());
    }
    // A host that copies views writes their copies back first, so this
    // sees what the system wrote through them.
    if let Some(h) = hooks() {
        h.invalidate_views(false);
    }
    let (tp, sp) = (t.ptr.cast::<f32>(), s.ptr.cast::<f32>().cast_const());
    let step = |row: usize| {
        for k in row * width..(row + 1) * width {
            // SAFETY: `k` is below count * width, both columns' length in
            // f32s; raw reads and writes, since target and source may be
            // one column.
            unsafe {
                let v = f64::from(*tp.add(k)) + f64::from(*sp.add(k)) * scale;
                *tp.add(k) = v as f32;
            }
        }
    };
    match rows {
        Some(rows) => rows.iter().for_each(|&r| step(r as usize)),
        None => (0..count).for_each(step),
    }
    Ok(())
}

/// A view's column the running code already borrows otherwise (an engine
/// call in progress holds it): the reason, with what to do.
fn taken(e: Error, component: &str) -> String {
    if e.kind() == ErrorKind::Access {
        format!(
            "the column view of '{component}' is refused: the engine holds that column for a call in progress; take the view outside that call"
        )
    } else {
        err(e)
    }
}

/// The entity list of view `view` in place, as one read-only column: a
/// u32 pair a row, index then generation (`Entity` is a little-endian
/// `u64` in memory). The host retires it with the view's columns
/// (`Hooks::invalidate_views`). A stale view answers why.
pub fn view_entities(view: u32) -> Result<Vec<ColumnPtr>, String> {
    HANDLES.with(|t| {
        let t = t.borrow();
        let Some((_, rec)) = t.views.get(view) else {
            return Err("stale view: views last for the system call (or, outside systems, until the next structural change) they were handed out in".into());
        };
        Ok(vec![ColumnPtr {
            // The record is live, so the archetype's entity list has not
            // moved since the view was made; the host only reads it.
            ptr: rec.entities.cast::<u8>().cast_mut(),
            len: rec.count as usize * std::mem::size_of::<og_ecs::Entity>(),
            writable: false,
        }])
    })
}

/// Explicitly release all column borrows held by a view slot so later
/// `world.get`/`world.set` calls inside the same system never collide with
/// borrowed views.
pub fn view_release(view: u32) {
    let slot_info = HANDLES.with(|t| {
        let mut t = t.borrow_mut();
        let (eng_id, rec) = t.views.get_mut(view)?;
        let (_, slot) = rec.lazy?;
        rec.columns.clear();
        Some((*eng_id, slot))
    });
    if let Some((eng_id, slot)) = slot_info {
        if let Some(h) = hooks() {
            h.invalidate_views(false);
        }
        if let Some(f) = running(eng_id) {
            f.views.borrow_mut().release_slot(slot);
        }
    }
}

/// Builds view records for a world query outside systems: their first
/// handle and how many they are.
pub(crate) fn world_query_views(eng: &Engine, desc: &QueryDesc) -> Result<(u32, u32), String> {
    let world = eng.world_ref()?;
    let tick = world.time().tick as u32;
    let st = eng.state.borrow();
    let mut records = Vec::new();
    for a in world.query(desc).map_err(err)? {
        let mut cols = Vec::new();
        for name in desc.write.iter() {
            let layout = st
                .layouts
                .get(name)
                .ok_or_else(|| format!("'{name}' is not a registered component"))?;
            let id = world.id_by_name(name).map_err(err)?;
            for f in layout.fields.iter() {
                let field = world.field_by_id(id, &f.name).map_err(err)?;
                let mut b = a.write_bytes(field).map_err(err)?;
                cols.push((
                    id.index(),
                    ColumnPtr {
                        ptr: b.as_mut_ptr(),
                        len: b.len(),
                        writable: true,
                    },
                ));
            }
        }
        records.push((
            ViewRecord {
                count: a.len() as u32,
                tick,
                entities: a.entities().as_ptr(),
                columns: cols,
                types: (0, 0),
                rows: a.filtered().then(|| a.rows()),
                lazy: None,
            },
            a.types(),
        ));
    }
    Ok(HANDLES.with(|t| {
        let mut t = t.borrow_mut();
        let t = &mut *t;
        let first = t.views.base.wrapping_add(t.views.items.len() as u32);
        let len = records.len() as u32;
        for (mut rec, types) in records {
            rec.types = (t.view_types.len() as u32, types.len() as u32);
            t.view_types
                .extend(types.iter().map(|id: &SchemaId| id.index()));
            t.views.push((eng.id, rec));
        }
        (first, len)
    }))
}
