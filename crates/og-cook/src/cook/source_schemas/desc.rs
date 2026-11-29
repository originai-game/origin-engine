//! Author inputs that take an IDL desc as it is: the schema is the IDL's
//! (`og_idl::type_schema`, written by build.rs from `crates/og-api/api/`)
//! and the value decodes through og-api's generated readers, so a field's
//! shape, default and range exist once, in the IDL.
use og_api::wire::FromJson;
use og_core::reflect::source::schemars::{self, JsonSchema};
use serde::{Deserialize, Deserializer};
use serde_json::{Map, Value};
use std::sync::OnceLock;

/// Names an IDL type for [`Desc`].
pub trait IdlType: FromJson + Default {
    const NAME: &'static str;
}

impl IdlType for og_api::wire::TerrainDesc {
    const NAME: &'static str = "TerrainDesc";
}

/// An IDL desc, checked against the IDL's schema and read by its generated
/// reader (absent fields take the IDL's defaults).
#[derive(Debug)]
pub struct Desc<T>(pub T);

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

impl<T: IdlType> JsonSchema for Desc<T> {
    // A reference to the adopted definition, never a definition of its own
    // (which would take the adopted one's name).
    fn inline_schema() -> bool {
        true
    }

    fn schema_name() -> std::borrow::Cow<'static, str> {
        format!("Desc_{}", T::NAME).into()
    }

    fn json_schema(generator: &mut schemars::SchemaGenerator) -> schemars::Schema {
        include(T::NAME, generator.definitions_mut());
        serde_json::json!({ "$ref": format!("#/$defs/{}", key(T::NAME)) })
            .try_into()
            .expect("a reference schema")
    }
}

impl<'de, T: IdlType> Deserialize<'de> for Desc<T> {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        let value = Value::deserialize(deserializer)?;
        let read = og_api::wire::value::<T>(&value, "")
            .map_err(|e| serde::de::Error::custom(e.trim_start_matches(": ")))?;
        Ok(Desc(read))
    }
}
