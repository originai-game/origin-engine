//! `describe`: the frame as data (docs/design.md §3.4). The visible
//! entities with their screen boxes, depth order and occlusion (from the
//! host's [`crate::SceneView`], the renderer's entity-id pass), their names,
//! archetypes and labels; the UI elements with their rects and text (the
//! same tree `dump_ui` writes); and the camera. Deterministic: the same
//! world gives the same JSON on every host and backend.

use crate::probe::Probe;
use og_ecs::World;
use serde_json::{Value, json};

fn round(v: f32, digits: i32) -> f64 {
    let mut k = 1.0f64;
    for _ in 0..digits.unsigned_abs() {
        k *= 10.0;
    }
    if digits < 0 {
        k = 1.0 / k;
    }
    (f64::from(v) * k).round() / k
}

fn rect(r: [f32; 4]) -> Value {
    json!({"x": round(r[0], 2), "y": round(r[1], 2), "width": round(r[2], 2), "height": round(r[3], 2)})
}

/// Which skeleton joints `describe` lists per entity (its `joints` param).
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Joints {
    /// Every joint of the skin, by humanoid role or node name.
    #[default]
    All,
    /// Only the joints with a humanoid role.
    Humanoid,
    /// None.
    None,
}

impl Joints {
    /// `describe`'s `joints` param: `all` (or absent), `humanoid` or `none`.
    pub fn parse(v: Option<&str>) -> Result<Joints, String> {
        match v {
            None | Some("all") => Ok(Joints::All),
            Some("humanoid") => Ok(Joints::Humanoid),
            Some("none") => Ok(Joints::None),
            Some(other) => Err(format!(
                "describe: joints is all, humanoid or none, not '{other}'"
            )),
        }
    }
}

impl Probe {
    /// `describe`: what the frame at the current tick shows, as data
    /// (IDL `probe.Description`). Entities are nearest first (`order` 0),
    /// then by id; without a scene view the entity list is empty and
    /// `pass` and `camera` are null.
    pub fn describe(&mut self, world: &World) -> Value {
        self.describe_with(world, Joints::All)
    }

    /// [`Probe::describe`], listing the skeletons' joints as `joints` says.
    pub fn describe_with(&mut self, world: &World, joints: Joints) -> Value {
        let seen = self.host.seen_now(world);
        let mut entities = Vec::new();
        let mut views = Vec::new();
        if let Some(seen) = &seen {
            // Each secondary camera's entities, and per entity the views
            // that show it.
            let mut shows: Vec<(og_ecs::Entity, String)> = Vec::new();
            for v in &seen.views {
                let id = self.names.id_of(world, v.entity);
                for s in &v.entities {
                    shows.push((s.entity, id.clone()));
                }
                views.push(json!({
                    "id": id,
                    "name": self.names.name_of(world, v.entity),
                    "kind": if v.mirror { "mirror" } else { "camera" },
                    "size": {"width": v.size.0, "height": v.size.1},
                    "entities": self.shown_entities(world, &v.entities, &[], joints),
                }));
            }
            entities = self.shown_entities(world, &seen.entities, &shows, joints);
        }
        let ui: Vec<Value> = self
            .host
            .ui
            .as_ref()
            .map(|ui| {
                ui.elements(world)
                    .iter()
                    .map(|e| {
                        json!({
                            "id": e.id, "parent": e.parent, "kind": e.kind, "role": e.role,
                            "text": e.text, "value": e.value, "states": e.states,
                            "opaque": e.opaque, "box": rect([e.x, e.y, e.width, e.height]),
                        })
                    })
                    .collect()
            })
            .unwrap_or_default();
        let surface = match self.host.ui.as_ref().and_then(|ui| ui.surface(world)) {
            Some((w, h, dpr)) => json!({"width": w, "height": h, "dpr": dpr}),
            None => match self.host.capture.as_ref().map(|c| c.target_size()) {
                Some((w, h)) if w > 0 => json!({"width": w, "height": h, "dpr": 1}),
                _ => Value::Null,
            },
        };
        let mut out = json!({
            "kind": "describe",
            "tick": world.time().tick,
            "surface": surface,
            "pass": seen.as_ref().map(|s| json!({"width": s.pass.0, "height": s.pass.1})),
            "camera": seen.as_ref().map_or(Value::Null, |s| s.camera.clone()),
            "entities": entities,
            "views": views,
            "ui": ui,
        });
        let prefabs = self.prefab_instances(world);
        if !prefabs.is_empty() {
            out["prefabs"] = Value::Array(prefabs);
        }
        out
    }

    /// The prefab instances in the world (entities whose og.PrefabLink is
    /// their own root), by prefab: `[{ prefab, instances }]`, sorted by
    /// prefab id, the instances by entity. Empty in a world that never
    /// placed a prefab.
    fn prefab_instances(&self, world: &World) -> Vec<Value> {
        const LINK: &str = "og.PrefabLink";
        let Some(writer) = self.host.scene_author.as_ref() else {
            return Vec::new();
        };
        let Ok(id) = world.id_by_name(LINK) else {
            return Vec::new();
        };
        let Ok(schema) = world.schema(id).cloned() else {
            return Vec::new();
        };
        let q = og_ecs::QueryDesc {
            read: vec![LINK.to_string()],
            ..og_ecs::QueryDesc::default()
        };
        let mut roots: Vec<og_ecs::Entity> = world
            .query(&q)
            .map(|q| q.flat_map(|v| v.entities().to_vec()).collect())
            .unwrap_or_default();
        og_core::sort::sort_by_key(&mut roots, |e| e.index());
        let mut by: std::collections::BTreeMap<String, Vec<Value>> = Default::default();
        for e in roots {
            let Ok(bytes) = world.get_bytes(e, id) else {
                continue;
            };
            let link = crate::value::component_json(&schema, &bytes);
            let root = link.get("root").and_then(Value::as_f64).map(|b| b as u64);
            if root != Some(e.to_bits()) {
                continue;
            }
            let Some(prefab) = link
                .get("prefab")
                .and_then(Value::as_f64)
                .and_then(|h| writer.prefab_id(h as u64))
            else {
                continue;
            };
            by.entry(prefab)
                .or_default()
                .push(json!(self.names.id_of(world, e)));
        }
        by.into_iter()
            .map(|(prefab, instances)| json!({ "prefab": prefab, "instances": instances }))
            .collect()
    }

    /// `shown` as described entities, nearest first (`order` 0), then by
    /// id; each names the views (`shows`: entity, view id) it shows in.
    fn shown_entities(
        &mut self,
        world: &World,
        shown: &[crate::Shown],
        shows: &[(og_ecs::Entity, String)],
        joints: Joints,
    ) -> Vec<Value> {
        let mut entities: Vec<(f32, String, Value)> = Vec::new();
        for s in shown {
            let id = self.names.id_of(world, s.entity);
            let archetype: Vec<String> = world
                .components_of(s.entity)
                .unwrap_or_default()
                .into_iter()
                .filter_map(|c| world.schema(c).ok().map(|schema| schema.name.clone()))
                .collect();
            let mut in_views: Vec<&str> = shows
                .iter()
                .filter(|(e, _)| *e == s.entity)
                .map(|(_, v)| v.as_str())
                .collect();
            in_views.dedup();
            let mut value = json!({
                "id": id,
                "name": self.names.name_of(world, s.entity),
                "order": 0,
                "archetype": archetype,
                "labels": s.labels,
                "box": rect(s.rect),
                "drawn": rect(s.drawn),
                "point": {"x": round(s.point[0], 2), "y": round(s.point[1], 2)},
                "depth": round(s.depth, 4),
                "coverage": round(s.coverage, 5),
                "occlusion": round(s.occlusion, 4),
                "views": in_views,
            });
            let listed: Vec<Value> = s
                .joints
                .iter()
                .filter(|j| match joints {
                    Joints::All => true,
                    Joints::Humanoid => j.humanoid,
                    Joints::None => false,
                })
                .map(|j| {
                    json!({
                        "name": j.name,
                        "point": {"x": round(j.point[0], 2), "y": round(j.point[1], 2)},
                        "depth": round(j.depth, 4),
                        "visible": j.visible,
                    })
                })
                .collect();
            if !listed.is_empty() {
                value["joints"] = Value::Array(listed);
            }
            entities.push((s.depth, id, value));
        }
        og_core::sort::sort_by(&mut entities, |a, b| {
            a.0.total_cmp(&b.0).then_with(|| a.1.cmp(&b.1))
        });
        entities
            .into_iter()
            .enumerate()
            .map(|(order, (_, _, mut v))| {
                v["order"] = json!(order);
                v
            })
            .collect()
    }
}

impl crate::probe::state::Host {
    /// The rects the UI draws opaque over the frame (`UiElement::opaque`).
    pub(crate) fn ui_cover(&self, world: &World) -> Vec<[f32; 4]> {
        self.ui
            .as_ref()
            .map(|ui| {
                ui.elements(world)
                    .iter()
                    .filter(|e| e.opaque && e.width > 0.0 && e.height > 0.0)
                    .map(|e| [e.x, e.y, e.width, e.height])
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The scene view's frame with the UI's opaque rects hiding what they cover.
    pub(crate) fn seen_now(&mut self, world: &World) -> Option<crate::Seen> {
        let cover = self.ui_cover(world);
        self.scene_view.as_mut().and_then(|v| v.seen(world, &cover))
    }
}
