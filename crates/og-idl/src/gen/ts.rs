//! The TypeScript declaration generator: `packages/engine/types/index.d.ts`.
//!
//! Mapping:
//! - top-placed module functions and column factories are named exports;
//!   root-placed functions, every component/resource/event token and every
//!   namespace-placed module live on the `og` namespace;
//! - structs, enums, unions, handles, interfaces, callbacks and record values
//!   are exported types named as in the IDL.

use super::{GENERATED_BY, default_json};
use crate::index::{Index, TypeDecl};
use crate::json::Json;
use crate::model::*;
use std::fmt::Write;

pub fn dts(ix: &Index<'_>) -> String {
    let mut g = Gen {
        ix,
        out: String::new(),
    };
    g.file();
    g.out
}

/// `packages/engine/types/internal.d.ts`: engine-internal transport and host
/// modules (`visibility = internal`), kept out of game authors' `index.d.ts`.
pub fn internal_dts(ix: &Index<'_>) -> String {
    let mut g = Gen {
        ix,
        out: String::new(),
    };
    g.internal_file();
    g.out
}

struct Gen<'a, 'b> {
    ix: &'b Index<'a>,
    out: String,
}

const PRELUDE: &str = r#"declare const valueType: unique symbol;
declare const handleType: unique symbol;

/**
 * Canonical 14-variant machine-readable error code matching `og_core::ErrorCode`
 * (3-tier error policy — one canonical signature per operation):
 * - Tier 1: Contract violations throw `OgError` with a specific `ErrorCode`.
 * - Tier 2: Expected misses (`find`, `nameOf`, `state`) return `T | null`.
 * - Tier 3: External/IO/load/platform/network/save operations return `Result<T>`.
 */
export type ErrorCode =
  | "DEAD_HANDLE"
  | "NOT_FOUND"
  | "ACCESS_DENIED"
  | "VIEW_BORROW_CONFLICT"
  | "OUT_OF_BOUNDS"
  | "RANGE_VIOLATION"
  | "SCHEMA_MISMATCH"
  | "PARSE_FAILED"
  | "IO_FAILED"
  | "PLATFORM_ERROR"
  | "NET_ERROR"
  | "INVALID_ARGUMENT"
  | "DETERMINISM_VIOLATION"
  | "INTERNAL";

/** Structured fields carried by `OgError`. */
export interface OgErrorData {
  readonly code: ErrorCode;
  readonly message: string;
  readonly hint?: string;
  readonly entity?: number;
  readonly component?: string;
  readonly system?: string;
}

/**
 * Structured engine error thrown for Tier 1 contract violations (stale views,
 * undeclared system access, borrow conflicts, out-of-bounds, determinism violations).
 */
export declare class OgError extends Error {
  readonly code: ErrorCode;
  readonly hint: string | undefined;
  readonly entity: number | undefined;
  readonly component: string | undefined;
  readonly system: string | undefined;
  constructor(data: OgErrorData);
}

/**
 * Fallible result returned by external/IO/load/platform/network/save/entity
 * operations: check `ok` before reading `value`. `reason` names the fix;
 * `code` and `hint` carry structured diagnostics when available.
 */
export type Result<T> =
  | { readonly ok: true; readonly value: T }
  | { readonly ok: false; readonly reason: string; readonly code?: ErrorCode; readonly hint?: string };

/** A checkpointed readable store with the svelte/store subscription contract. */
export interface UiReadable<T> {
  readonly source: UiSource;
  subscribe(run: (value: T) => void, invalidate?: () => void): () => void;
}
/** Setters return errors as values in addition to reporting them on the scope. */
export interface UiWritable<T> extends UiReadable<T> {
  set(value: T): Result<void>;
  update(updater: (value: T) => T): Result<void>;
}
/** First-subscriber start and last-subscriber cleanup; synchronous only. */
export type UiStart<T> = (set: (value: T) => void, update: (fn: (value: T) => T) => void) => void | (() => void);
export type UiStores = UiReadable<unknown> | readonly UiReadable<unknown>[];
export type UiStoreValues<S> = S extends UiReadable<infer T> ? T
  : { [K in keyof S]: S[K] extends UiReadable<infer T> ? T : never };
export type UiDerive<S extends UiStores, T> = (values: UiStoreValues<S>) => T;
/** A collection store. Templates render it with a mandatory-key each block. */
export interface UiCollection<T> extends UiReadable<readonly T[]> {
  keys(): readonly string[];
  row(key: string): Result<T>;
  insert(row: T, before?: string): Result<void>;
  remove(key: string): Result<void>;
  move(key: string, before?: string): Result<void>;
  patch(key: string, fields: Partial<T>): Result<void>;
  /** Patch many rows in one exchange with the engine, each as patch(key, fields) does, in order: a HUD's markers each tick. A refused row (an unknown key, a field of another type) is the answer's reason; the other rows are patched. */
  patchAll(rows: readonly { readonly key: string; readonly fields: Partial<T> }[]): Result<void>;
}
/** A column kind: what one field of a component or resource stores. */
export type ColumnKind = keyof ColumnKinds;

/**
 * One field of a reflected layout, made by a column factory
 * (`f32(100, { min: 0 })`, `Vector3()`). `default` is the value a new
 * component or resource starts with.
 */
export interface FieldSpec<K extends ColumnKind = ColumnKind> {
  readonly kind: K;
  readonly default: ColumnKinds[K]["value"];
  readonly options: FieldOptions;
  /** A `str` field's capacity in bytes; absent for every other kind. */
  readonly capacity?: number;
}

/** The column kinds a list holds: one number (`f32`, `f64`, `u32`, `i32`) or a handle. */
export type ListKind = {
  [K in ColumnKind]: ColumnKinds[K]["value"] extends number ? K : never;
}[ColumnKind];

/**
 * A list field, made by `list(of, capacity)`: at most `list` values of the
 * element's kind, starting empty. Its value is a frozen array: read it as a
 * copy, write it whole (`post.custom = [...post.custom, h]`).
 */
export interface ListSpec<K extends ListKind = ListKind> {
  readonly kind: K;
  readonly default: readonly ColumnKinds[K]["value"][];
  readonly options: FieldOptions;
  /** The capacity in elements, 1 to 1024. */
  readonly list: number;
}

/** A reflected layout: field names to field specs. */
export type Fields = { readonly [field: string]: FieldSpec | ListSpec };

/** The value of a layout: each field as its column's value type, a list as a read-only array of it. */
export type FieldValues<F extends Fields> = {
  -readonly [K in keyof F]: F[K] extends { readonly list: number }
    ? readonly ColumnKinds[F[K]["kind"]]["value"][]
    : ColumnKinds[F[K]["kind"]]["value"];
};

/** The typed views of a layout: each field as its column's typed array. */
export type ColumnViews<F extends Fields> = {
  readonly [K in keyof F]: ColumnKinds[F[K]["kind"]]["array"];
};

/** A registered component: the token systems, queries and the world take. */
export interface ComponentType<F extends Fields = Fields, V = FieldValues<F>> {
  readonly kind: "component";
  readonly name: string;
  readonly fields: F;
  readonly [valueType]: V;
}

/** A registered resource: a reflected singleton. */
export interface ResourceType<F extends Fields = Fields, V = FieldValues<F>> {
  readonly kind: "resource";
  readonly name: string;
  readonly fields: F;
  readonly [valueType]: V;
}

/** A registered event type. */
export interface EventType<V = unknown> {
  readonly kind: "event";
  readonly name: string;
  readonly [valueType]: V;
}

/** Any component token. */
export type AnyComponent = ComponentType<any, any>;
/** Any resource token. */
export type AnyResource = ResourceType<any, any>;
/** Any event token. */
export type AnyEvent = EventType<any>;
/** Any reflected token a system may declare: a component or a resource. */
export type AnyReflected = AnyComponent | AnyResource;

/** The value a token stands for: a component's fields, a resource object, an event payload. */
export type Value<T> = T extends { readonly [valueType]: infer V } ? V : never;

/** The typed column views of a component token, as `ArchetypeView.column` returns them. */
export type View<T> = T extends ComponentType<infer F, any> ? ColumnViews<F> : never;

/** The names of a component token's fields that hold one handle (an Entity, a TableRow, an asset): two u32 words a row, which `ArchetypeView.handle` reads. */
export type HandleField<T> = T extends ComponentType<infer F, any>
  ? {
      [K in keyof F]: F[K] extends { readonly list: number }
        ? never
        : ColumnKinds[F[K]["kind"]] extends { readonly array: Uint32Array; readonly stride: 2 }
          ? K
          : never;
    }[keyof F] & string
  : never;
"#;

impl<'a> Gen<'a, '_> {
    fn line(&mut self, s: &str) {
        self.out.push_str(s);
        self.out.push('\n');
    }

    fn file(&mut self) {
        self.line(&format!("// {GENERATED_BY}"));
        let api = self.ix.api;
        self.line(&format!("// {} API.", api.package));
        self.line("");
        for d in &api.doc {
            self.line(&format!("// {d}"));
        }
        self.line("");
        self.out.push_str(PRELUDE);
        self.line("");
        self.column_kinds();
        for module in &api.modules {
            if module.visibility == Visibility::Internal {
                continue;
            }
            self.module(module);
        }
        self.root();
    }

    fn internal_file(&mut self) {
        self.line(&format!("// {GENERATED_BY}"));
        self.line("// Engine-internal host and transport declarations (`visibility = internal`).");
        self.line("// Not exported to game authors via `@origingame/engine`.");
        self.line("");
        let mut imports = std::collections::BTreeSet::new();
        let internal_names: std::collections::BTreeSet<&str> = self
            .ix
            .api
            .modules
            .iter()
            .filter(|m| m.visibility == Visibility::Internal)
            .flat_map(|m| m.items.iter().map(Item::name))
            .collect();
        let mut collect_ty = |ty: &TypeRef| {
            fn walk(
                ty: &TypeRef,
                ix: &Index<'_>,
                internal: &std::collections::BTreeSet<&str>,
                out: &mut std::collections::BTreeSet<String>,
            ) {
                if let TypeRef::Named { name, args } = ty {
                    if name == "Result" {
                        out.insert("Result".to_string());
                    } else if !internal.contains(name.as_str()) && ix.decl(name).is_some() {
                        out.insert(name.clone());
                    }
                    for a in args {
                        walk(a, ix, internal, out);
                    }
                }
            }
            walk(ty, self.ix, &internal_names, &mut imports);
        };
        for m in self
            .ix
            .api
            .modules
            .iter()
            .filter(|m| m.visibility == Visibility::Internal)
        {
            for item in &m.items {
                match item {
                    Item::Struct(s) => {
                        for f in &s.fields {
                            collect_ty(&f.ty);
                        }
                    }
                    Item::Union(u) => {
                        for c in &u.cases {
                            if let Some(p) = &c.payload {
                                collect_ty(p);
                            }
                        }
                    }
                    Item::Fn(f) => {
                        for p in &f.params {
                            collect_ty(&p.ty);
                        }
                        collect_ty(&f.returns);
                    }
                    Item::Interface(i) => {
                        if let Some(base) = &i.extends
                            && !internal_names.contains(base.as_str())
                        {
                            collect_ty(&TypeRef::named(base));
                        }
                        for mem in &i.members {
                            match mem {
                                Member::Prop(p) => collect_ty(&p.ty),
                                Member::Fn(f) => {
                                    for p in &f.params {
                                        collect_ty(&p.ty);
                                    }
                                    collect_ty(&f.returns);
                                }
                            }
                        }
                    }
                    Item::Callback(c) => {
                        for p in &c.params {
                            collect_ty(&p.ty);
                        }
                        collect_ty(&c.returns);
                    }
                    Item::Value(v) => collect_ty(&v.ty),
                    Item::Record(r) => {
                        for f in &r.fields {
                            collect_ty(&f.ty);
                        }
                    }
                    _ => {}
                }
            }
        }
        if !imports.is_empty() {
            let list: Vec<&str> = imports.iter().map(String::as_str).collect();
            self.line(&format!(
                "import type {{ {} }} from \"./index.d.ts\";",
                list.join(", ")
            ));
            self.line("");
        }
        for module in &self.ix.api.modules {
            if module.visibility != Visibility::Internal {
                continue;
            }
            self.module(module);
        }
    }

    fn column_kinds(&mut self) {
        self.line("/** Every column kind, from the IDL's `column` declarations. */");
        self.line("export interface ColumnKinds {");
        let columns: Vec<&Column> = self
            .ix
            .api
            .modules
            .iter()
            .flat_map(|m| m.items.iter())
            .filter_map(|i| match i {
                Item::Column(c) => Some(c),
                _ => None,
            })
            .collect();
        for c in columns.into_iter().filter(|c| !c.list) {
            self.jsdoc("  ", &c.doc, &[]);
            let value = self.column_ty(&c.value);
            let stride = if c.capacity {
                "number".to_string()
            } else {
                c.stride.to_string()
            };
            self.line(&format!(
                "  {}: {{ readonly array: {}; readonly stride: {stride}; readonly value: {} }};",
                c.name, c.array, value
            ));
        }
        self.line("}");
        self.line("");
    }

    fn module(&mut self, m: &Module) {
        let bar = "─".repeat(60usize.saturating_sub(m.name.len()));
        self.line(&format!("// ── {} {bar}", m.name));
        for d in &m.doc {
            self.line(&format!("// {d}"));
        }
        self.line("");
        for item in &m.items {
            match item {
                Item::Fn(f) if m.place == Place::Top => {
                    self.function("export declare function ", f);
                }
                Item::Fn(_) => {}
                Item::Const(c) => {
                    self.jsdoc("", &c.doc, &[]);
                    self.line(&format!(
                        "export declare const {}: {};",
                        c.name,
                        const_type(c)
                    ));
                }
                Item::Handle(h) => {
                    self.jsdoc("", &h.doc, &["A generational handle: a number the engine hands out. A dead handle is an error value, never a crash.".to_string()]);
                    self.line(&format!(
                        "export type {} = number & {{ readonly [handleType]: \"{}\" }};",
                        h.name, h.name
                    ));
                }
                Item::Struct(s) => self.structure(s),
                Item::Enum(e) => {
                    let mut doc = e.doc.clone();
                    for v in &e.variants {
                        doc.push(format!("- `\"{}\"`: {}", v.name, v.doc.join(" ")));
                    }
                    for p in &e.patterns {
                        doc.push(format!("- `{}`: {}", p.name, p.doc.join(" ")));
                    }
                    self.jsdoc("", &doc, &[]);
                    let variants: Vec<String> = e
                        .variants
                        .iter()
                        .map(|v| format!("\"{}\"", v.name))
                        .chain(e.patterns.iter().map(|p| format!("`{}`", p.name)))
                        .collect();
                    self.line(&format!(
                        "export type {} = {};",
                        e.name,
                        variants.join(" | ")
                    ));
                }
                Item::Union(u) => {
                    self.jsdoc("", &u.doc, &[]);
                    self.line(&format!("export type {} =", u.name));
                    for (i, c) in u.cases.iter().enumerate() {
                        let end = if i + 1 == u.cases.len() { ";" } else { "" };
                        let body = match &u.repr {
                            UnionRepr::Primitive => c.payload.as_ref().map_or_else(
                                || "null".into(),
                                |p| {
                                    // Recursive aliases need an object literal here, not
                                    // recursion through the Record/Readonly mapped aliases.
                                    if p.name() == "Map" {
                                        format!(
                                            "{{ readonly [key: string]: {} }}",
                                            self.ty(&p.args()[0], &[])
                                        )
                                    } else {
                                        self.ty(p, &[])
                                    }
                                },
                            ),
                            UnionRepr::Tagged(tag) => {
                                let tag = format!("{{ readonly {tag}: \"{}\" }}", c.name);
                                match &c.payload {
                                    Some(p) => format!("({tag} & {p})"),
                                    None => tag,
                                }
                            }
                        };
                        self.line(&format!("  /** {} */", escape(&c.doc.join(" "))));
                        self.line(&format!("  | {body}{end}"));
                    }
                }
                Item::Interface(i) => self.interface(i),
                Item::Callback(c) => {
                    let tags = self.param_tags(&c.params);
                    self.jsdoc("", &c.doc, &tags);
                    let params = self.params(&c.params, &[], false);
                    let ret = self.ty(&c.returns, &[]);
                    self.line(&format!("export type {} = ({params}) => {ret};", c.name));
                }
                Item::Column(c) if c.list => {
                    let tags = vec![
                        "A list field: stored in the element's typed array, (capacity + 1) of its lanes per entity, the count first.".to_string(),
                        "@param of The element's column factory, called for its kind: `u32()`, `Asset()`, `Post()` (its default and options are not used).".to_string(),
                        "@param capacity The most elements it holds, 1 to 1024.".to_string(),
                        "@param options Label and docs (a list has no range and is not tunable).".to_string(),
                    ];
                    self.jsdoc("", &c.doc, &tags);
                    self.line(&format!(
                        "export declare function {}<K extends ListKind>(of: FieldSpec<K>, capacity: number, options?: FieldOptions): ListSpec<K>;",
                        c.name
                    ));
                }
                Item::Column(c) if c.capacity => {
                    let value = self.ty(&c.value, &[]);
                    let tags = vec![
                        format!(
                            "A `{}` field: stored in a `{}` whose stride is its capacity.",
                            c.name, c.array
                        ),
                        "@param capacity The most bytes of UTF-8 it holds, 1 to 4096: four per character covers any script."
                            .to_string(),
                        "@param value The field's default; omitted, the empty string.".to_string(),
                        "@param options Label and docs (a string has no range and is not tunable).".to_string(),
                    ];
                    self.jsdoc("", &c.doc, &tags);
                    self.line(&format!(
                        "export declare function {}(capacity: number, value?: {value}, options?: FieldOptions): FieldSpec<\"{}\">;",
                        c.name, c.name
                    ));
                }
                Item::Column(c) => {
                    let value = self.column_ty(&c.value);
                    let tags = vec![
                        format!(
                            "A `{}` field: stored in a `{}` with stride {}.",
                            c.name, c.array, c.stride
                        ),
                        "@param value The field's default; omitted, the column's zero value."
                            .to_string(),
                        "@param options Range, unit, label, docs and the tunable flag.".to_string(),
                    ];
                    self.jsdoc("", &c.doc, &tags);
                    self.line(&format!(
                        "export declare function {}(value?: {value}, options?: FieldOptions): FieldSpec<\"{}\">;",
                        c.name, c.name
                    ));
                }
                Item::Record(r) => self.record_value(r),
                Item::Value(v) if m.place == Place::Top => {
                    self.jsdoc("", &v.doc, &[]);
                    let ty = self.ty(&v.ty, &[]);
                    self.line(&format!("export declare const {}: {ty};", v.name));
                }
                Item::Value(_) => continue,
            }
            self.line("");
        }
    }

    fn structure(&mut self, s: &Struct) {
        let mutable = self.ix.is_column_value(&s.name);
        let extra: Vec<String> = if s.desc {
            vec!["A desc: every field may be omitted and then takes its documented default; `{}` is valid.".to_string()]
        } else {
            vec![]
        };
        self.jsdoc("", &s.doc, &extra);
        self.line(&format!("export interface {} {{", s.name));
        let mut group = None;
        for f in &s.fields {
            self.group_heading(&s.groups, &mut group, f);
            let mut tags = self.field_tags(f, s.desc);
            let spawn_params = s.name == "VfxSpawnDesc" && f.name == "params";
            if spawn_params {
                tags.insert(0, "By position or name (og.vfx.info's params). Omitted names keep their file defaults.".into());
            }
            self.jsdoc("  ", &f.doc, &tags);
            let opt = if s.desc || f.optional { "?" } else { "" };
            let ro = if mutable { "" } else { "readonly " };
            let ty = self.ty(&f.ty, &[]);
            // The TypeScript spawn wrapper resolves names before the host call.
            if spawn_params {
                self.line(&format!(
                    "  readonly params?: {ty} | Readonly<Record<string, number>>;"
                ));
                self.line("  /** Play only these `when` switches (1 unless given in params). Ungated elements are unaffected. */");
                self.line("  readonly solo?: readonly string[];");
                self.line("  /** Turn off these `when` switches, even when soloed. */");
                self.line("  readonly mute?: readonly string[];");
                continue;
            }
            self.line(&format!("  {ro}{}{opt}: {ty};", f.name));
        }
        self.line("}");
    }

    fn record_value(&mut self, r: &Record) {
        let what = match r.kind {
            RecordKind::Component => format!(
                "The value of the `{}` component (token `og.{}`).",
                r.name, r.name
            ),
            RecordKind::Resource => format!("The `{}` resource (token `og.{}`).", r.name, r.name),
            RecordKind::Event => format!(
                "The payload of the `{}` event (token `og.{}`).",
                r.name, r.name
            ),
        };
        self.jsdoc("", &r.doc, &[what]);
        self.line(&format!("export interface {} {{", r.name));
        let mut group = None;
        for f in &r.fields {
            self.group_heading(&r.groups, &mut group, f);
            let tags = self.field_tags(f, false);
            self.jsdoc("  ", &f.doc, &tags);
            let ro = if f.readonly || r.kind == RecordKind::Event {
                "readonly "
            } else {
                ""
            };
            let ty = self.column_ty(&f.ty);
            self.line(&format!("  {ro}{}: {ty};", f.name));
        }
        for m in &r.methods {
            self.function("  ", m);
        }
        self.line("}");
    }

    fn interface(&mut self, i: &Interface) {
        self.jsdoc("", &i.doc, &[]);
        let ext = i
            .extends
            .as_ref()
            .map(|b| format!(" extends {b}"))
            .unwrap_or_default();
        self.line(&format!("export interface {}{ext} {{", i.name));
        for m in &i.members {
            match m {
                Member::Prop(p) => {
                    self.jsdoc("  ", &p.doc, &[]);
                    let ty = self.ty(&p.ty, &[]);
                    self.line(&format!("  readonly {}: {ty};", p.name));
                }
                Member::Fn(f) => self.function("  ", f),
            }
        }
        self.line("}");
    }

    fn root(&mut self) {
        self.line("// ── og ──────────────────────────────────────────────────────────");
        self.line("");
        self.line("/**");
        self.line(" * The engine's root object: root functions (`og.game`), every engine");
        self.line(" * component, resource and event token (`og.Transform`, `og.Time`), and one");
        self.line(" * namespace per module (`og.load`, `og.commands`).");
        self.line(" */");
        self.line("export declare namespace og {");
        let api = self.ix.api;
        for m in &api.modules {
            if m.visibility == Visibility::Internal {
                continue;
            }
            for item in &m.items {
                match item {
                    Item::Fn(f) if m.place == Place::Root => self.function("  function ", f),
                    Item::Record(r) => self.token(r),
                    _ => {}
                }
            }
            let fns: Vec<&Function> = m
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Fn(f) => Some(f),
                    _ => None,
                })
                .collect();
            let values: Vec<&ValueDecl> = m
                .items
                .iter()
                .filter_map(|i| match i {
                    Item::Value(v) => Some(v),
                    _ => None,
                })
                .collect();
            if m.place == Place::Root {
                for v in &values {
                    self.jsdoc("  ", &v.doc, &[]);
                    let ty = self.ty(&v.ty, &[]);
                    self.line(&format!("  const {}: {ty};", v.name));
                }
            }
            if m.place == Place::Namespace && !(fns.is_empty() && values.is_empty()) {
                self.jsdoc("  ", &m.doc, &[]);
                self.line(&format!("  namespace {} {{", m.name));
                for f in fns {
                    self.function("    function ", f);
                }
                for v in values {
                    self.jsdoc("    ", &v.doc, &[]);
                    let ty = self.ty(&v.ty, &[]);
                    self.line(&format!("    const {}: {ty};", v.name));
                }
                self.line("  }");
            }
        }
        self.line("}");
    }

    fn token(&mut self, r: &Record) {
        self.jsdoc("  ", &r.doc, &[]);
        let fields: Vec<String> = r
            .fields
            .iter()
            .map(|f| match self.ix.list(&f.ty) {
                Some((element, _)) => {
                    format!("readonly {}: ListSpec<\"{}\">", f.name, element.name())
                }
                None => format!("readonly {}: FieldSpec<\"{}\">", f.name, f.ty.name()),
            })
            .collect();
        let layout = if fields.is_empty() {
            "{}".to_string()
        } else {
            format!("{{ {} }}", fields.join("; "))
        };
        let ty = match r.kind {
            RecordKind::Component => format!("ComponentType<{layout}, {}>", r.name),
            RecordKind::Resource => format!("ResourceType<{layout}, {}>", r.name),
            RecordKind::Event => format!("EventType<{}>", r.name),
        };
        self.line(&format!("  const {}: {ty};", r.name));
    }

    /// `prefix name<G>(params): R;` with its JSDoc. `prefix` carries the
    /// indentation and the declaration keyword.
    fn function(&mut self, prefix: &str, f: &Function) {
        let indent: String = prefix.chars().take_while(|c| *c == ' ').collect();
        let mut tags = self.param_tags(&f.params);
        if !f.returns_doc.is_empty() {
            tags.push(format!("@returns {}", f.returns_doc.join(" ")));
        }
        let mut doc = f.doc.clone();
        doc.extend(super::access_sentence(f));
        self.jsdoc(&indent, &doc, &tags);
        let generics = if f.generics.is_empty() {
            String::new()
        } else {
            let gs: Vec<String> = f.generics.iter().map(|g| self.generic(g, f.host)).collect();
            format!("<{}>", gs.join(", "))
        };
        let params = self.params(&f.params, &f.generics, true);
        let ret = self.ty(&f.returns, &f.generics);
        self.line(&format!("{prefix}{}{generics}({params}): {ret};", f.name));
    }

    fn generic(&self, generic: &Generic, host: bool) -> String {
        // TS-owned values are checked when checkpointed, not restricted to a
        // recursive index-signature type during inference. Such a constraint
        // narrows primitive defaults to literals and rejects ordinary interfaces.
        if !host && generic.bound.name() == "WireValue" {
            generic.name.clone()
        } else {
            format!("{} extends {}", generic.name, self.ty(&generic.bound, &[]))
        }
    }

    fn params(&self, params: &[Param], generics: &[Generic], allow_optional: bool) -> String {
        let omit = crate::model::omittable(params, self.ix);
        params
            .iter()
            .zip(omit)
            .map(|(p, o)| {
                let opt = if allow_optional && o { "?" } else { "" };
                format!("{}{opt}: {}", p.name, self.ty(&p.ty, generics))
            })
            .collect::<Vec<_>>()
            .join(", ")
    }

    fn param_tags(&self, params: &[Param]) -> Vec<String> {
        params
            .iter()
            .map(|p| {
                let mut s = format!("@param {} {}", p.name, p.doc.join(" "));
                if let Some(d) = &p.default
                    && let Some(j) = default_json(self.ix, &p.ty, Some(d))
                {
                    let _ = write!(s, " Default `{}`.", compact(&j));
                }
                s
            })
            .collect()
    }

    fn field_tags(&self, f: &Field, desc: bool) -> Vec<String> {
        let mut tags = Vec::new();
        if (f.default.is_some() || desc)
            && let Some(j) = default_json(self.ix, &f.ty, f.default.as_deref())
        {
            tags.push(format!("@default {}", compact(&j)));
        }
        match (f.min, f.max) {
            (Some(lo), Some(hi)) => tags.push(format!("@range {lo}..{hi}")),
            (Some(lo), None) => tags.push(format!("@range {lo}..")),
            (None, Some(hi)) => tags.push(format!("@range ..{hi}")),
            _ => {}
        }
        if let Some(s) = f.step {
            tags.push(format!("@step {s}"));
        }
        if let Some(n) = self.ix.capacity(&f.ty) {
            tags.push(format!(
                "@capacity {n} bytes of UTF-8 ({}({n})); longer text is refused, never truncated",
                f.ty.name()
            ));
        }
        if let Some((element, n)) = self.ix.list(&f.ty) {
            tags.push(format!(
                "@capacity {n} elements (List.{element}.{n}): reading answers a frozen copy (push throws); write a whole array, refused over the capacity, never truncated"
            ));
        }
        if let Some(u) = &f.unit {
            let doc = self
                .ix
                .units
                .get(u.as_str())
                .map(|u| u.doc.join(" "))
                .unwrap_or_default();
            tags.push(format!("@unit {u} ({doc})"));
        }
        if let Some(l) = &f.label {
            tags.push(format!("@label {l}"));
        }
        if let Some(w) = &f.worldspace {
            tags.push(format!(
                "@worldspace {w} (how og.WorldOrigin's shift moves it)"
            ));
        }
        if f.tunable {
            tags.push("@tunable".to_string());
        }
        if f.readonly {
            tags.push("@readonly written by the engine".to_string());
        }
        tags
    }

    /// A `// ── Heading ──` comment (and its doc) where a field starts a new `group`.
    fn group_heading<'g>(
        &mut self,
        groups: &'g [FieldGroup],
        current: &mut Option<&'g str>,
        f: &Field,
    ) {
        let Some(name) = f.group.as_deref() else {
            return;
        };
        if *current == Some(name) {
            return;
        }
        let g = groups
            .iter()
            .find(|g| g.name == name)
            .expect("a declared group");
        *current = Some(&g.name);
        self.line(&format!("  // ── {} ──", g.name));
        for d in &g.doc {
            self.line(format!("  // {d}").trim_end());
        }
    }

    fn jsdoc(&mut self, indent: &str, doc: &[String], tags: &[String]) {
        if doc.is_empty() && tags.is_empty() {
            return;
        }
        if tags.is_empty() && doc.len() == 1 && doc[0].len() + indent.len() < 90 {
            self.line(&format!("{indent}/** {} */", escape(&doc[0])));
            return;
        }
        self.line(&format!("{indent}/**"));
        for d in doc {
            self.line(format!("{indent} * {}", escape(d)).trim_end());
        }
        if !doc.is_empty() && !tags.is_empty() {
            self.line(&format!("{indent} *"));
        }
        for t in tags {
            self.line(&format!("{indent} * {}", escape(t)));
        }
        self.line(&format!("{indent} */"));
    }

    fn column_ty(&self, ty: &TypeRef) -> String {
        if let Some((element, _)) = self.ix.list(ty) {
            return format!("readonly {}[]", paren(&self.column_ty(element)));
        }
        self.ty(ty, &[])
    }

    /// An IDL type expression in TypeScript.
    fn ty(&self, ty: &TypeRef, generics: &[Generic]) -> String {
        let (name, args) = match ty {
            TypeRef::Int(n) => return n.to_string(),
            TypeRef::Named { name, args } => (name.as_str(), args.as_slice()),
        };
        if generics.iter().any(|g| g.name == name) {
            return name.to_string();
        }
        if self.ix.capacity(ty).is_some() {
            // A text field (`str<48>`) reads and writes as a string.
            return "string".into();
        }
        let arg = |i: usize| self.ty(&args[i], generics);
        match name {
            "Void" => "void".into(),
            "bool" => "boolean".into(),
            "i32" | "u32" | "f32" | "f64" => "number".into(),
            "String" => "string".into(),
            "Bytes" => "Uint8Array".into(),
            "This" => "this".into(),
            "List" => format!("readonly {}[]", paren(&arg(0))),
            "Map" => format!("Readonly<Record<string, {}>>", arg(0)),
            "Option" => format!("{} | null", arg(0)),
            "OneOf" => format!("{} | {}", arg(0), arg(1)),
            "Result" => format!("Result<{}>", arg(0)),
            "Partial" => format!("Partial<{}>", arg(0)),
            "Value" | "View" => {
                let a = args[0].name();
                let is_record = matches!(self.ix.decl(a), Some(TypeDecl::Record(_)));
                match (name, is_record) {
                    ("Value", true) => a.to_string(),
                    (_, true) => format!("View<typeof og.{a}>"),
                    _ => format!("{name}<{a}>"),
                }
            }
            "HandleField" => format!("HandleField<{}>", arg(0)),
            "FieldValue" => format!("Value<{}>[{}]", arg(0), arg(1)),
            "Array" => {
                let n = match args.get(1) {
                    Some(TypeRef::Int(n)) => *n as usize,
                    _ => 0,
                };
                let one = arg(0);
                format!("[{}]", vec![one; n].join(", "))
            }
            "ComponentType" | "ResourceType" | "UiReadable" | "UiWritable" | "UiStart"
            | "UiCollection" => {
                format!("{name}<{}>", arg(0))
            }
            "EventType" => format!("EventType<FieldValues<{}>>", arg(0)),
            "UiDerive" => format!("UiDerive<{}, {}>", arg(0), arg(1)),
            other => other.to_string(),
        }
    }
}

/// `packages/engine/src/generated/exports.ts`: every column factory but the
/// ones that take a capacity (`str`, `list`, written by hand in `schema.ts`)
/// and every constant, as the package's named exports. Generated, so a
/// column or a constant the IDL gains is exported without a hand edit.
pub fn exports_ts(ix: &Index<'_>) -> String {
    let mut out = format!(
        "// {GENERATED_BY}\n\
         // The column factories and constants the IDL declares, re-exported by src/index.ts.\n\
         // A factory's default is its kind's zero value: an enum's first variant, a null handle.\n\n\
         import type * as Api from \"@origingame/engine\";\n\
         import {{ fieldSpec as spec }} from \"../records.ts\";\n"
    );
    for m in &ix.api.modules {
        let columns: Vec<&Column> = m
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Column(c) if !c.capacity && !c.list => Some(c),
                _ => None,
            })
            .collect();
        let consts: Vec<&Const> = m
            .items
            .iter()
            .filter_map(|i| match i {
                // A list constant's members are written to vocabulary.ts instead,
                // which the provider and host modules read without the runtime.
                Item::Const(c) if !c.ty.is_string_list() => Some(c),
                _ => None,
            })
            .collect();
        if columns.is_empty() && consts.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n// {}", m.name);
        for c in columns {
            let value = default_json(ix, &c.value, None)
                .unwrap_or_else(|| panic!("column `{}` has no default value", c.name));
            let value = match ix.decl(c.value.name()) {
                Some(TypeDecl::Enum(e)) if !e.patterns.is_empty() => {
                    format!(
                        "{} as Api.ColumnKinds[\"{}\"][\"value\"]",
                        compact(&value),
                        c.name
                    )
                }
                Some(TypeDecl::Enum(_) | TypeDecl::Handle(_)) => {
                    format!("{} as Api.{}", compact(&value), c.value.name())
                }
                _ => compact(&value),
            };
            let _ = writeln!(
                out,
                "export const {n} = ((value = {value}, options) => spec(\"{n}\", value, options)) as typeof Api.{n};",
                n = c.name
            );
        }
        // The constants are src/generated/consts.ts's: the runtime values the
        // hosts that import this file alone (the shell) read without the rest.
        if !consts.is_empty() {
            let _ = writeln!(
                out,
                "export {{ {} }} from \"./consts.ts\";",
                consts
                    .iter()
                    .map(|c| c.name.as_str())
                    .collect::<Vec<_>>()
                    .join(", ")
            );
        }
    }
    out
}

/// `packages/engine/src/generated/consts.ts`: the IDL's module constants as
/// runtime values (`exports.ts` re-exports them beside the column
/// factories). Generated, so a constant the IDL gains is exported without a
/// hand edit, and a host that wants only the values imports this file
/// without the runtime (`packages/engine/shell/wire.ts`).
pub fn consts_ts(ix: &Index<'_>) -> String {
    let mut out = format!(
        "// {GENERATED_BY}\n\
         // The IDL's module constants, as runtime values.\n\
         // src/generated/exports.ts re-exports these beside the column factories.\n\n\
         import type * as Api from \"@origingame/engine\";\n"
    );
    for m in &ix.api.modules {
        let consts: Vec<&Const> = m
            .items
            .iter()
            .filter_map(|i| match i {
                // A list constant's members are written to vocabulary.ts instead,
                // which the provider and host modules read without the runtime.
                Item::Const(c) if !c.ty.is_string_list() => Some(c),
                _ => None,
            })
            .collect();
        if consts.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n// {}", m.name);
        for c in consts {
            let _ = writeln!(
                out,
                "export const {n}: typeof Api.{n} = {v};",
                n = c.name,
                v = const_literal(c)
            );
        }
    }
    out
}

/// The IDL's list constants (`List.String`): each value is its members,
/// whitespace-separated in one string, written as a readonly array. Emitted
/// apart from [`exports_ts`], whose column factories import the runtime: the
/// provider and host modules read the vocabulary without it.
pub fn vocabulary_ts(ix: &Index<'_>) -> String {
    let mut out = format!(
        "// {GENERATED_BY}\n\
         // The IDL's list constants (`List.String`): each const's value is its members,\n\
         // whitespace-separated in one string, as a readonly array. Emitted apart from\n\
         // exports.ts, whose column factories import the runtime: provider and host\n\
         // modules read these without it.\n"
    );
    for m in &ix.api.modules {
        let consts: Vec<(&Const, &str)> = m
            .items
            .iter()
            .filter_map(|i| match i {
                Item::Const(c) if c.ty.is_string_list() => {
                    if let Literal::String(s) = &c.value {
                        Some((c, s.as_str()))
                    } else {
                        None
                    }
                }
                _ => None,
            })
            .collect();
        if consts.is_empty() {
            continue;
        }
        let _ = writeln!(out, "\n// {}", m.name);
        for (c, members) in consts {
            let _ = writeln!(out, "\n/** {} */", c.doc.join(" "));
            let _ = writeln!(
                out,
                "export const {} = [{}] as const;",
                c.name,
                list_members(members).join(", ")
            );
        }
    }
    out
}

/// A constant's value as a TypeScript literal (its declared type too).
fn const_literal(c: &Const) -> String {
    match &c.value {
        Literal::String(s) => Json::str(s.clone()).render().trim_end().to_string(),
        v => crate::values::show(v),
    }
}

/// A string-list constant's members as TypeScript string literals.
fn list_members(s: &str) -> Vec<String> {
    s.split_whitespace()
        .map(Json::str)
        .map(|j| j.render().trim_end().to_string())
        .collect()
}

/// A constant's TypeScript type: its value as a literal type; a list
/// constant's members a readonly tuple.
fn const_type(c: &Const) -> String {
    if c.ty.is_string_list()
        && let Literal::String(s) = &c.value
    {
        return format!("readonly [{}]", list_members(s).join(", "));
    }
    const_literal(c)
}

fn paren(t: &str) -> String {
    // `readonly` too: a list of lists is `readonly (readonly T[])[]`.
    if t.contains(" | ") || t.contains("=>") || t.contains(" & ") || t.starts_with("readonly ") {
        format!("({t})")
    } else {
        t.to_string()
    }
}

fn escape(s: &str) -> String {
    s.replace("*/", "*\\/")
}

/// One-line JSON for doc tags.
fn compact(j: &Json) -> String {
    match j {
        Json::Null => "null".into(),
        Json::Bool(b) => b.to_string(),
        Json::Num(n) => n.clone(),
        Json::Str(_) => j.render().trim_end().to_string(),
        Json::Arr(items) => format!(
            "[{}]",
            items.iter().map(compact).collect::<Vec<_>>().join(", ")
        ),
        Json::Obj(pairs) if pairs.is_empty() => "{}".into(),
        Json::Obj(pairs) => format!(
            "{{ {} }}",
            pairs
                .iter()
                .map(|(k, v)| format!("{k}: {}", compact(v)))
                .collect::<Vec<_>>()
                .join(", ")
        ),
    }
}

// ── forms for the wiki ────────────────────────────────────────────────────

/// A function's TypeScript form as `index.d.ts` declares it, after its name:
/// `<C extends AnyComponent>(entity: Entity, component: C): boolean`.
pub(crate) fn signature(ix: &Index<'_>, f: &Function) -> String {
    let g = Gen {
        ix,
        out: String::new(),
    };
    let generics = if f.generics.is_empty() {
        String::new()
    } else {
        let gs: Vec<String> = f
            .generics
            .iter()
            .map(|generic| g.generic(generic, f.host))
            .collect();
        format!("<{}>", gs.join(", "))
    };
    let params = g.params(&f.params, &f.generics, true);
    let ret = g.ty(&f.returns, &f.generics);
    format!("{generics}({params}): {ret}")
}

/// A callback type's TypeScript form: `(q: Query, time: Time) => void`.
pub(crate) fn callback_signature(ix: &Index<'_>, c: &Callback) -> String {
    let g = Gen {
        ix,
        out: String::new(),
    };
    format!(
        "({}) => {}",
        g.params(&c.params, &[], false),
        g.ty(&c.returns, &[])
    )
}

/// A type's TypeScript form, as `index.d.ts` writes it.
pub(crate) fn type_text(ix: &Index<'_>, ty: &TypeRef, generics: &[Generic]) -> String {
    Gen {
        ix,
        out: String::new(),
    }
    .ty(ty, generics)
}

/// One-line JSON, as the declarations' doc tags show defaults.
pub(crate) fn compact_json(j: &Json) -> String {
    compact(j)
}
