//! Author inputs that take an IDL desc: the schema is the IDL's
//! (`og_idl::type_schema`, written by build.rs from `crates/og-api/api/`)
//! and the value decodes through og-api's generated readers, so a field's
//! shape, default and range exist once, in the IDL. A desc whose fields
//! hold run-time handles (a path, a geometry) or indices the cook resolves
//! by name takes those fields from a cook struct instead ([`Cooked`]).
use og_api::wire::{FromWire, WireValue, encode_value};
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::de::DeserializeOwned;
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use std::any::TypeId;
use std::collections::HashMap;
use std::sync::{Mutex, OnceLock};

/// Names an IDL type for [`Desc`].
pub trait IdlType: FromWire + Default {
    const NAME: &'static str;
}

macro_rules! idl_types {
    ($($t:ident),* $(,)?) => {$(
        impl IdlType for og_api::wire::$t {
            const NAME: &'static str = stringify!($t);
        }
    )*};
}

idl_types!(
    TerrainDesc,
    TerrainGround,
    TerrainSoftDesc,
    TerrainTrackLook,
    BufferGeometryDesc,
    BoxGeometryDesc,
    PlaneGeometryDesc,
    SphereGeometryDesc,
    CylinderGeometryDesc,
    ConeGeometryDesc,
    CapsuleGeometryDesc,
    TorusGeometryDesc,
    RingGeometryDesc,
    CircleGeometryDesc,
    TubeGeometryDesc,
    ShapeGeometryDesc,
    ExtrudeGeometryDesc,
    LatheGeometryDesc,
    PolyhedronGeometryDesc,
    RockGeometryDesc,
    SolidGeometryDesc,
    SweepGeometryDesc,
    CsgGeometryDesc,
    MergeGeometriesDesc,
    PlaceBand,
    PlaceExclusion,
    PlaceLayer,
    CurveDesc,
    MirrorAxis,
    SplineAlongDesc,
    BuildingDesc,
    CorridorSection,
    CorridorVaryDesc,
    CreatureDesc,
    PropDesc,
    SuccessionSpecies,
    SuccessionDisturbance,
    SurfaceDesc,
);

/// The fields a cook struct supplies in place of an IDL desc's, by their
/// JSON names: a struct of them (`deny_unknown_fields`, camelCase) whose
/// schema is an object's. `()` supplies none.
pub trait Cooked: DeserializeOwned + JsonSchema + 'static {
    /// Whether it supplies any field, without making its schema (which may
    /// hold the desc again, as a CSG operand holds a geometry).
    const SOME: bool = true;

    /// Its fields' JSON names, read from its schema once.
    fn names() -> Vec<String> {
        static NAMES: OnceLock<Mutex<HashMap<TypeId, Vec<String>>>> = OnceLock::new();
        let names = NAMES.get_or_init(Default::default);
        if let Some(n) = names
            .lock()
            .expect("cook field names")
            .get(&TypeId::of::<Self>())
        {
            return n.clone();
        }
        // Outside the lock: the schema may name other cook structs.
        let mut generator = schemars::SchemaGenerator::default();
        let n: Vec<String> = match Self::json_schema(&mut generator).get("properties") {
            Some(Value::Object(p)) => p.keys().cloned().collect(),
            _ => panic!("{} is not an object's schema", Self::schema_name()),
        };
        names
            .lock()
            .expect("cook field names")
            .insert(TypeId::of::<Self>(), n.clone());
        n
    }
}

impl Cooked for () {
    const SOME: bool = false;
    fn names() -> Vec<String> {
        Vec::new()
    }
}

impl IdlType for og_api::wire::PlaceEdit {
    const NAME: &'static str = "PlaceEdit";
}

/// An IDL desc, checked against the IDL's schema and read by its generated
/// reader (absent fields take the IDL's defaults). With a [`Cooked`] `X`,
/// `X`'s fields replace the desc's of the same names (in schema and value;
/// the desc's own stay at their defaults) and read into `X`.
#[derive(Clone, Debug)]
pub struct Desc<T, X = ()>(pub T, pub X);

impl<T> Desc<T> {
    pub fn into_inner(self) -> T {
        self.0
    }
}

/// Every IDL data type's schema, by name.
fn defs() -> &'static Map<String, Value> {
    static DEFS: OnceLock<Map<String, Value>> = OnceLock::new();
    DEFS.get_or_init(|| {
        let schema: Value =
            serde_json::from_str(include_str!(concat!(env!("OUT_DIR"), "/api.schema.json")))
                .expect("the IDL type schema is JSON");
        match schema.get("$defs") {
            Some(Value::Object(defs)) => defs.clone(),
            _ => panic!("the IDL type schema has no $defs"),
        }
    })
}

/// The definition key an IDL type takes among the cook's own: prefixed, so
/// an IDL name never collides with a cook input's.
fn key(name: &str) -> String {
    format!("og.{name}")
}

/// `schema` with its `#/$defs/X` references renamed to [`key`], and each
/// type it names (transitively) added to `out`.
fn adopt(schema: &Value, out: &mut Map<String, Value>) -> Value {
    match schema {
        Value::Object(o) => {
            let mut copy = Map::new();
            for (k, v) in o {
                if k == "$ref"
                    && let Some(name) = v.as_str().and_then(|r| r.strip_prefix("#/$defs/"))
                {
                    include(name, out);
                    copy.insert(k.clone(), Value::String(format!("#/$defs/{}", key(name))));
                } else {
                    copy.insert(k.clone(), adopt(v, out));
                }
            }
            Value::Object(copy)
        }
        Value::Array(a) => Value::Array(a.iter().map(|v| adopt(v, out)).collect()),
        v => v.clone(),
    }
}

fn include(name: &str, out: &mut Map<String, Value>) {
    let k = key(name);
    if out.contains_key(&k) {
        return;
    }
    // Claim the key first, so a recursive type stops here.
    out.insert(k.clone(), Value::Bool(true));
    let def = defs()
        .get(name)
        .unwrap_or_else(|| panic!("{name} is not an IDL data type"));
    let adopted = adopt(def, out);
    out.insert(k, adopted);
}

impl<T: IdlType, X: Cooked> JsonSchema for Desc<T, X> {
    // Without cook fields, a reference to the adopted definition, never a
    // definition of its own (which would take the adopted one's name).
    fn inline_schema() -> bool {
        !X::SOME
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        if !X::SOME {
            format!("Desc_{}", T::NAME).into()
        } else {
            X::schema_name()
        }
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        include(T::NAME, generator.definitions_mut());
        if !X::SOME {
            return serde_json::json!({ "$ref": format!("#/$defs/{}", key(T::NAME)) })
                .try_into()
                .expect("a reference schema");
        }
        // The IDL's definition without the replaced fields, then X's.
        let mut def = generator.definitions()[&key(T::NAME)].clone();
        let cook = X::json_schema(generator);
        let names: Vec<String> = match cook.get("properties") {
            Some(Value::Object(p)) => p.keys().cloned().collect(),
            _ => panic!("{} is not an object's schema", X::schema_name()),
        };
        let o = def.as_object_mut().expect("an IDL desc is an object");
        if let Some(Value::Object(p)) = o.get_mut("properties") {
            p.retain(|k, _| !names.contains(k));
            if let Some(Value::Object(c)) = cook.get("properties") {
                p.extend(c.clone());
            }
        }
        let mut required: Vec<Value> = match o.remove("required") {
            Some(Value::Array(r)) => r
                .into_iter()
                .filter(|k| !names.iter().any(|n| k == n))
                .collect(),
            _ => Vec::new(),
        };
        if let Some(Value::Array(r)) = cook.get("required") {
            required.extend(r.iter().cloned());
        }
        if !required.is_empty() {
            o.insert("required".into(), Value::Array(required));
        }
        o.insert("additionalProperties".into(), Value::Bool(false));
        def.try_into().expect("an object schema")
    }
}

impl<'de, T: IdlType, X: Cooked> Deserialize<'de> for Desc<T, X> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let mut value = Value::deserialize(deserializer)?;
        let names = X::names();
        let mut cook = Map::new();
        if let Value::Object(o) = &mut value {
            for n in &names {
                if let Some(v) = o.remove(n) {
                    cook.insert(n.clone(), v);
                }
            }
        }
        // This is native author storage, not an ABI JSON representation. Use
        // the same generated typed reader as runtime descs, not a second
        // typed decoder maintained by the cook.
        let bytes = encode_value(&WireValue::from(value));
        let read = og_api::wire::decode::<T>(Some(&bytes), "")
            .map_err(|e| serde::de::Error::custom(e.trim_start_matches(": ")))?;
        let cooked = if !X::SOME {
            serde_json::from_value(Value::Null)
        } else {
            serde_json::from_value(Value::Object(cook))
        }
        .map_err(serde::de::Error::custom)?;
        Ok(Desc(read, cooked))
    }
}
