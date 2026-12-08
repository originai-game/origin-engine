//! Recursive JSON field-mask projection (`--fields a,b.c,items.id`).

use serde_json::{Map, Value};
use std::collections::BTreeMap;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct FieldMask {
    children: BTreeMap<String, FieldMask>,
}

impl FieldMask {
    /// Parses a comma-separated dotted path list such as `"id,items.name,meta.size"`.
    pub fn parse(spec: &str) -> Result<Self, String> {
        let mut root = Self::default();
        let mut count = 0usize;
        for raw in spec.split(',') {
            let trimmed = raw.trim();
            if trimmed.is_empty() {
                continue;
            }
            let mut node = &mut root;
            for part in trimmed.split('.') {
                let part = part.trim();
                if part.is_empty() {
                    return Err(format!("invalid empty segment in --fields '{spec}'"));
                }
                node = node.children.entry(part.to_owned()).or_default();
            }
            count += 1;
        }
        if count == 0 {
            return Err("--fields must name at least one field".into());
        }
        Ok(root)
    }

    /// Projects `value` to keep only fields selected by this mask.
    /// Arrays of objects are projected element-wise; scalar values pass through.
    pub fn apply(&self, value: Value) -> Value {
        if self.children.is_empty() {
            return value;
        }
        match value {
            Value::Object(mut map) => {
                let mut out = Map::new();
                for (key, sub) in &self.children {
                    if let Some(v) = map.remove(key) {
                        out.insert(key.clone(), sub.apply(v));
                    }
                }
                Value::Object(out)
            }
            Value::Array(items) => {
                Value::Array(items.into_iter().map(|item| self.apply(item)).collect())
            }
            other => other,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn projects_nested_objects_and_arrays() {
        let mask = FieldMask::parse("ok,items.id,meta.size").unwrap();
        let input = json!({
            "ok": true,
            "extra": 123,
            "items": [
                { "id": "a", "damage": 10 },
                { "id": "b", "damage": 20 }
            ],
            "meta": { "size": 2, "hash": "abc" }
        });
        assert_eq!(
            mask.apply(input),
            json!({
                "ok": true,
                "items": [{ "id": "a" }, { "id": "b" }],
                "meta": { "size": 2 }
            })
        );
    }
}
