//! Checked named graphs resolve canonical model bindings to native clip slots.
use super::*;
use og_anim::GraphSource;
use og_blob::BlobWriter;
use std::collections::btree_map::Entry;

pub(crate) static GRAPH: KindDef = KindDef {
    name: "animgraph",
    extensions: &[],
    by_content: false,
    streams: false,
    plan,
};
pub(crate) static KINDS: &[&KindDef] = &[&GRAPH];

pub(crate) fn declaration(
    input: source_schemas::media::animgraph::Animgraph,
) -> Result<GraphSource, String> {
    let definition = og_anim::GraphDefinition {
        params: input.params,
        motions: input.motions,
        layers: input.layers,
    };
    let graph = og_anim::SpriteGraph::new(&definition).map_err(|e| e.to_string())?;
    let source = GraphSource {
        asset: graph.asset,
        clips: graph.clips,
        sprite: input.sprite,
        bindings: input
            .bindings
            .into_iter()
            .map(|b| og_anim::ClipBinding {
                name: b.name,
                source: b.source.id,
                clip: b.clip,
            })
            .collect(),
    };
    source.validate().map_err(|e| e.to_string())?;
    Ok(source)
}

fn plan<'a>(
    cx: &Cx<'a>,
    state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let result = (|| -> Result<(Vec<u8>, Vec<u8>), String> {
        let graph = s
            .animgraph
            .as_ref()
            .ok_or("animation graph requires file.animgraph")?;
        let mut deps = Vec::new();
        // A model binds many clips: its names and stamp are read once.
        let mut read = BTreeMap::new();
        let mut rests = BTreeMap::new();
        let mixed = !graph.sprite
            && graph
                .bindings
                .iter()
                .any(|b| b.source != graph.bindings[0].source);
        for b in &graph.bindings {
            let source = cx
                .sources
                .iter()
                .find(|s| s.rel == b.source)
                .ok_or_else(|| {
                    format!(
                        "bind '{}': source '{}' is not a model asset",
                        b.name, b.source
                    )
                })?;
            let g = source.gltf.as_ref().ok_or_else(|| {
                format!(
                    "bind '{}': '{}' did not import as a model",
                    b.name, b.source
                )
            })?;
            let (names, stamp) = match read.entry(&b.source) {
                Entry::Occupied(e) => e.into_mut(),
                Entry::Vacant(e) => {
                    let settings = anim_settings(source)?;
                    let names = anim::clip_names(
                        g,
                        &settings,
                        cx.assets_dir,
                        source.settings.libraries.get(),
                        cx.rigs,
                    )?;
                    let mut stamp = source.hash.to_le_bytes().to_vec();
                    stamp.extend_from_slice(
                        anim::dependencies(cx.assets_dir, &settings, cx.rigs, source).as_bytes(),
                    );
                    if mixed {
                        let order = model::node_order(&g.doc, &mut |_| (0, 0)).map_err(|e| e.0)?;
                        let rig = model::skin_report::rest_skeleton(g, &order);
                        let joints: Vec<_> = g
                            .doc
                            .skins()
                            .flat_map(|s| s.joints())
                            .map(|j| order.new_index[j.index()])
                            .collect();
                        rests.insert(&b.source, (rig, order.new_index, settings.clips, joints));
                    }
                    e.insert((names, stamp))
                }
            };
            if !names.contains(&b.clip) {
                return Err(format!(
                    "bind '{}': '{}' has no clip '{}'; available: {}",
                    b.name,
                    b.source,
                    b.clip,
                    names.join(", ")
                ));
            }
            if mixed && b.source != graph.bindings[0].source {
                let base = &graph.bindings[0].source;
                let (rig, indices, authored, joints) = &rests[&b.source];
                let (target, _, _, target_joints) = &rests[base];
                let nodes = anim::binding_nodes(g, authored, indices, &b.clip)?;
                anim::check_rest(
                    (rig, joints.iter().copied()),
                    (target, target_joints.iter().copied()),
                    nodes,
                )
                .map_err(|e| {
                    format!(
                        "bind '{}' clip '{}' from '{}' against '{base}': {e}",
                        b.name, b.clip, b.source
                    )
                })?;
            }
            deps.extend_from_slice(stamp);
        }
        Ok((graph.to_bytes(), deps))
    })();
    match result {
        Ok((text, deps)) => {
            let mut notes = Vec::new();
            if let Some(graph) = s.animgraph.as_ref().filter(|g| g.sprite) {
                for layer in &graph.asset.layers {
                    if layer.mode == og_anim::LayerMode::Additive {
                        notes.push(format!("warning: 2D animation ignores additive layer '{}'; use an override layer", layer.name));
                    } else if !layer.mask.is_empty() {
                        notes.push(format!("warning: 2D animation applies layer '{}' to the entire pose, ignoring its mask", layer.name));
                    }
                }
                notes.push("Flipbook selects one leaf at a frame boundary; Skeleton2D blends the two heaviest leaves".into());
            }
            let st = stamp(&[Area::Anim], &[b"animgraph", &hash, &deps, &text]);
            outs.push((
                s.rel.clone(),
                format::AnimGraph::NAME,
                st,
                Box::new(GraphJob(text, notes)),
            ));
        }
        Err(e) => state.early_errors.push((s.rel.clone(), "animgraph", e)),
    }
}

struct GraphJob(Vec<u8>, Vec<String>);
impl Job for GraphJob {
    fn cook(&self, p: &Planned, _: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let mut w = BlobWriter::new(format::AnimGraph::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::AnimGraphMeta {
                data_bytes: self.0.len() as u32,
            }],
            format::row_hash::<format::AnimGraphMeta>(),
        )
        .raw("data", self.0.clone(), 16);
        Ok((w.finish(), self.1.clone()))
    }
    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::content(&self.0, false)
    }
}
