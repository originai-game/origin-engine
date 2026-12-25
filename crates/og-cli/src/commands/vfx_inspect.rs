//! `og inspect vfx <id> [--project <dir>] [--no-cook] [--json]`: deterministic
//! read-only engineering facts for a `file.vfx`, `file.particles`, `file.effect`,
//! or `file.vfx2d` asset. Reports objective facts only (zero taste scores).

use crate::action::subprocess::stamp_ok;
use crate::action::{Action, ActionOutput, PositionalArg, ProjectCtx, Scope};
use crate::output_error::OgCliError;
use og_anim::cooked::BundleAnim;
use og_cook::fx::cooked::{Effect, Emitter, Resource};
use og_cook::runtime::Bundle;
use og_cook::vfx::{Vfx, VfxKind};
use og_core::reflect::source::schemars::{self, JsonSchema};
use og_render_data::{ColorSource, ParticleRender, SubTrigger};
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::collections::BTreeSet;
use std::fmt::Write as _;
use std::path::Path;

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct InspectVfxReq {
    /// Content ID or file path of the VFX asset.
    pub id: String,
    /// Skip incremental cook before inspecting the bundle.
    #[serde(default)]
    pub no_cook: bool,
}

pub struct InspectVfxAction;

impl Action for InspectVfxAction {
    type Req = InspectVfxReq;
    type Resp = Value;

    const NAME: &'static str = "inspect.vfx";
    const CLI_PATH: &'static str = "inspect vfx";
    const SUMMARY: &'static str =
        "Read deterministic VFX composition, budget, and compatibility facts";
    const SCOPE: Scope = Scope::Author;
    const POSITIONALS: &'static [PositionalArg] = &[PositionalArg {
        field: "id",
        required: true,
        variadic: false,
    }];

    fn run(&self, ctx: &ProjectCtx, req: InspectVfxReq) -> Result<ActionOutput<Value>, OgCliError> {
        let root = ctx.require_root()?;
        let facts = collect_facts(root, &req.id, req.no_cook)
            .map_err(|e| OgCliError::new("CLI_INSPECT_ERROR", e))?;
        let val = serde_json::to_value(&facts)
            .map_err(|e| OgCliError::new("CLI_SERIALIZE_ERROR", e.to_string()))?;
        Ok(ActionOutput::new(stamp_ok(val, true)).with_human(format_human(&facts)))
    }
}

#[derive(Clone, Debug, PartialEq, Serialize)]
#[serde(rename_all = "camelCase")]
pub(crate) struct VfxFacts {
    pub id: String,
    pub kind: String,
    pub duration: Option<f32>,
    pub looping: Option<bool>,
    pub sustain: Option<[f32; 2]>,
    pub element_count: usize,
    pub event_count: usize,
    pub param_count: usize,
    pub params: Vec<og_cook::vfx::VfxParam>,
    pub events: Vec<og_cook::vfx::VfxEventKey>,
    pub elements: Vec<ElementFact>,
    pub particle_slot_budget: u64,
    pub cpu_fallback_reasons: Vec<String>,
    pub layered2d_unsupported: Vec<String>,
    pub ui_effect_unsupported: Vec<String>,
    pub color_sources: Vec<String>,
    pub unused_params: Vec<String>,
    pub hook_shaders: Vec<String>,
    pub derived_inline_assets: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Serialize)]
pub(crate) struct ElementFact {
    index: usize,
    kind: &'static str,
    at: f32,
    life: f32,
    when: Option<String>,
    amount: Option<String>,
    stretch: Option<String>,
    /// An emitter's particle slots, its sub-emitters' included: its
    /// capacity, not what it spawns or keeps alive (`og preview vfx`
    /// and the render dump count those).
    slots: Option<u64>,
}

fn normalize_id(raw: &str) -> String {
    let trimmed = raw.trim().trim_start_matches("./");
    let stripped = trimmed
        .strip_prefix("content/")
        .unwrap_or(trimmed)
        .trim_end_matches(".tsx")
        .trim_end_matches(".ts");
    og_cook::runtime::asset_id(stripped).to_string()
}

pub(crate) fn resolve_asset_id(bundle: &Bundle, raw: &str) -> Result<String, String> {
    let norm = normalize_id(raw);
    if bundle.read(&norm).is_ok() {
        return Ok(norm);
    }
    if !norm.starts_with('@') && !norm.starts_with("base/") {
        let with_base = format!("base/{norm}");
        if bundle.read(&with_base).is_ok() {
            return Ok(with_base);
        }
    }
    Err(format!(
        "no `{norm}` in the cooked project: it is written in content/ (`base/fx/hit` in content/fx/hit.ts); `og check` lists what a file of that name has wrong"
    ))
}

fn push_unique(out: &mut Vec<String>, item: impl Into<String>) {
    let s = item.into();
    if !out.contains(&s) {
        out.push(s);
    }
}

fn color_source_label(src: ColorSource) -> String {
    match src {
        ColorSource::Literal { .. } => "literal".to_string(),
        ColorSource::LookOutline { .. } => "lookOutline".to_string(),
        ColorSource::LookAccent { index, .. } => format!("lookAccent[{index}]"),
        ColorSource::MoodTinted { .. } => "moodTinted".to_string(),
    }
}

pub(crate) fn collect_facts(
    project: &Path,
    raw_id: &str,
    no_cook: bool,
) -> Result<VfxFacts, String> {
    if !no_cook {
        let report = og_cook::cook_project(project, &og_cook::CookOptions::default())
            .map_err(|e| e.to_string())?;
        if !report.ok() {
            return Err(format!("cook failed:\n{}", report.errors().join("\n")));
        }
    }
    let bundle = Bundle::open(&project.join("cooked")).map_err(|e| e.to_string())?;
    let id = resolve_asset_id(&bundle, raw_id)?;
    let bytes = bundle.read(&id).map_err(|e| e.to_string())?;

    if let Ok(vfx) = bundle.vfx(&id, &bytes) {
        return Ok(facts_from_vfx(&bundle, &id, &vfx));
    }
    if let Ok(em) = bundle.emitter(&id, &bytes) {
        return Ok(facts_from_emitter(&bundle, &id, &em));
    }
    if let Ok(ef) = bundle.effect(&id, &bytes) {
        return Ok(facts_from_effect(&id, &ef));
    }
    if let Ok(sheet) = bundle.load_flipbook(&id) {
        // The cooked sheet format is shared with ordinary file.flipbook assets.
        let checked =
            og_cook::cook::source_project::Project::open(project).map_err(|e| e.to_string())?;
        let index = og_cook::cook::source_index::Index::open(project, &checked)
            .map_err(|e| e.to_string())?;
        if index
            .entries
            .get(&id)
            .is_none_or(|entry| entry.factory != "vfx2d")
        {
            return Err(format!(
                "`{id}` is a flipbook, not a checked file.vfx2d effect"
            ));
        }
        let duration = sheet
            .clips
            .first()
            .map(|c| c.durations.iter().copied().sum::<f32>());
        let looping = sheet
            .clips
            .first()
            .map(|c| c.mode != og_anim::FlipMode::Once);
        return Ok(VfxFacts {
            id,
            kind: "vfx2d".to_string(),
            duration,
            looping,
            sustain: None,
            element_count: sheet.frames.len(),
            event_count: sheet.clips.iter().map(|c| c.events.len()).sum(),
            param_count: 0,
            params: vec![],
            events: vec![],
            elements: vec![],
            particle_slot_budget: 0,
            cpu_fallback_reasons: Vec::new(),
            layered2d_unsupported: Vec::new(),
            ui_effect_unsupported: Vec::new(),
            color_sources: Vec::new(),
            unused_params: Vec::new(),
            hook_shaders: Vec::new(),
            derived_inline_assets: Vec::new(),
        });
    }
    Err(format!(
        "asset `{id}` is not a VFX (`vfx`, `particles`, `effect`, or `vfx2d`)"
    ))
}

fn inspect_effect_blob(
    bundle: &Bundle,
    effect_id: &str,
    color_sources: &mut Vec<String>,
    hook_shaders: &mut Vec<String>,
    derived_inline_assets: &mut Vec<String>,
) {
    if effect_id.contains("#effect-") {
        push_unique(derived_inline_assets, effect_id);
    }
    let Ok(bytes) = bundle.read(effect_id) else {
        return;
    };
    let Ok(ef) = bundle.effect(effect_id, &bytes) else {
        return;
    };
    if let Some(src) = ef.data.color_source {
        push_unique(color_sources, color_source_label(src));
    }
    for r in &ef.resources {
        if let Resource::Shader(shader_id) = r {
            push_unique(hook_shaders, shader_id.clone());
        }
    }
}

#[allow(clippy::too_many_arguments)]
fn inspect_emitter_blob(
    bundle: &Bundle,
    emitter_id: &str,
    seen: &mut BTreeSet<String>,
    slot_budget: &mut u64,
    cpu_reasons: &mut Vec<String>,
    layered2d_unsupported: &mut Vec<String>,
    ui_unsupported: &mut Vec<String>,
    color_sources: &mut Vec<String>,
    hook_shaders: &mut Vec<String>,
    derived_inline_assets: &mut Vec<String>,
    check_layered_sprite: bool,
) {
    if emitter_id.contains("#emitter-") {
        push_unique(derived_inline_assets, emitter_id);
    }
    if seen.contains(emitter_id) {
        return;
    }
    let Ok(bytes) = bundle.read(emitter_id) else {
        return;
    };
    let Ok(em) = bundle.emitter(emitter_id, &bytes) else {
        return;
    };
    // Guard only the current recursion path: every instance owns its slots.
    seen.insert(emitter_id.to_string());
    let data = &em.data;
    *slot_budget += u64::from(data.max_particles);
    if let Some(src) = data.color_source {
        push_unique(color_sources, color_source_label(src));
    }
    if !data.events.is_empty() {
        push_unique(cpu_reasons, "events");
    }
    if matches!(data.render, ParticleRender::Sprite { .. }) && !data.sub_emitters.is_empty() {
        push_unique(cpu_reasons, "spriteWithSubEmitters");
    }
    if check_layered_sprite && !matches!(data.render, ParticleRender::Sprite { .. }) {
        push_unique(layered2d_unsupported, "emitterNonSprite");
    }
    for label in og_ui::tree::undrawn_emitter(data) {
        push_unique(ui_unsupported, label);
    }

    // Materials are resources, but child instances are per sub-emitter binding.
    for res in &em.resources {
        if let Resource::Effect(ef_id) = res {
            inspect_effect_blob(
                bundle,
                ef_id,
                color_sources,
                hook_shaders,
                derived_inline_assets,
            );
        }
    }

    // Check child sub-emitter GPU eligibility (matches og-render/particles_gpu/gpu_plan.rs::gpu_subs_ok).
    for sub in &data.sub_emitters {
        let sub_id = match em.resources.get(sub.emitter.index()) {
            Some(Resource::Emitter(id)) => id.as_str(),
            _ => continue,
        };
        if let Ok(sb) = bundle.read(sub_id)
            && let Ok(ce) = bundle.emitter(sub_id, &sb)
        {
            if matches!(ce.data.render, ParticleRender::Sprite { .. }) {
                push_unique(cpu_reasons, "subEmitterSpriteRender");
            }
            if sub.trigger == SubTrigger::Life
                && (ce.data.rate_over_time.is_some()
                    || ce.data.bursts.len() > 2
                    || ce.data.bursts.iter().any(|b| b.cycles > 16))
            {
                push_unique(cpu_reasons, "lifeSubEmitterComplexRateOrBursts");
            }
        }
        inspect_emitter_blob(
            bundle,
            sub_id,
            seen,
            slot_budget,
            cpu_reasons,
            layered2d_unsupported,
            ui_unsupported,
            color_sources,
            hook_shaders,
            derived_inline_assets,
            false,
        );
    }
    seen.remove(emitter_id);
}

fn facts_from_vfx(bundle: &Bundle, id: &str, vfx: &Vfx) -> VfxFacts {
    let mut slot_budget = 0u64;
    let mut cpu_reasons = Vec::new();
    let mut layered2d_unsupported = Vec::new();
    let mut ui_unsupported = Vec::new();
    let mut color_sources = Vec::new();
    let mut hook_shaders = Vec::new();
    let mut derived_inline_assets = Vec::new();
    let mut seen_emitters = BTreeSet::new();
    let mut used_params = BTreeSet::new();
    let mut element_slots = vec![None; vfx.elements.len()];

    for (i, el) in vfx.elements.iter().enumerate() {
        for p in [el.when, el.amount, el.stretch].into_iter().flatten() {
            used_params.insert(p);
        }
        if let Some(src) = el.color_source {
            push_unique(&mut color_sources, color_source_label(src));
        }
        match &el.kind {
            VfxKind::Emitter { id: em_id, .. } => {
                let before = slot_budget;
                inspect_emitter_blob(
                    bundle,
                    em_id,
                    &mut seen_emitters,
                    &mut slot_budget,
                    &mut cpu_reasons,
                    &mut layered2d_unsupported,
                    &mut ui_unsupported,
                    &mut color_sources,
                    &mut hook_shaders,
                    &mut derived_inline_assets,
                    true,
                );
                element_slots[i] = Some(slot_budget - before);
            }
            VfxKind::Mesh { effect, .. } => {
                push_unique(&mut ui_unsupported, "mesh");
                inspect_effect_blob(
                    bundle,
                    effect,
                    &mut color_sources,
                    &mut hook_shaders,
                    &mut derived_inline_assets,
                );
            }
            VfxKind::Trail { effect, .. } => {
                push_unique(&mut ui_unsupported, "trail");
                if let Some(ef_id) = effect {
                    inspect_effect_blob(
                        bundle,
                        ef_id,
                        &mut color_sources,
                        &mut hook_shaders,
                        &mut derived_inline_assets,
                    );
                }
            }
            VfxKind::Beam { effect, .. } => {
                push_unique(&mut layered2d_unsupported, "beam");
                push_unique(&mut ui_unsupported, "beam");
                if let Some(ef_id) = effect {
                    inspect_effect_blob(
                        bundle,
                        ef_id,
                        &mut color_sources,
                        &mut hook_shaders,
                        &mut derived_inline_assets,
                    );
                }
            }
            VfxKind::Light { .. } => {
                push_unique(&mut layered2d_unsupported, "light");
                push_unique(&mut ui_unsupported, "light");
            }
            VfxKind::Decal { .. } => {
                push_unique(&mut layered2d_unsupported, "decal");
                push_unique(&mut ui_unsupported, "decal");
            }
            VfxKind::Solid { .. } => {
                push_unique(&mut layered2d_unsupported, "solid");
                push_unique(&mut ui_unsupported, "solid");
            }
            VfxKind::Debris(_) => {
                push_unique(&mut layered2d_unsupported, "debris");
                push_unique(&mut ui_unsupported, "debris");
            }
            VfxKind::Body(b) => {
                push_unique(&mut layered2d_unsupported, "body");
                push_unique(&mut ui_unsupported, "body");
                if let Some(ef_id) = &b.effect {
                    inspect_effect_blob(
                        bundle,
                        ef_id,
                        &mut color_sources,
                        &mut hook_shaders,
                        &mut derived_inline_assets,
                    );
                }
            }
            VfxKind::Screen(_) => {
                push_unique(&mut layered2d_unsupported, "screen");
                push_unique(&mut ui_unsupported, "screen");
            }
            VfxKind::Field(f) => {
                push_unique(&mut ui_unsupported, el.kind.name());
                use og_cook::vfx::VfxFieldKind::{Fog, Water};
                if matches!(f.what, Fog { .. } | Water { .. }) {
                    push_unique(&mut layered2d_unsupported, el.kind.name());
                }
            }
            VfxKind::HitStop | VfxKind::SlowMotion { .. } | VfxKind::Contact { .. } => {
                push_unique(&mut ui_unsupported, el.kind.name());
            }
            VfxKind::Glow { .. }
            | VfxKind::Shake { .. }
            | VfxKind::Sound { .. }
            | VfxKind::Flipbook { .. } => {}
        }
    }

    let unused_params = vfx
        .params
        .iter()
        .enumerate()
        .filter(|(idx, _)| !used_params.contains(idx))
        .map(|(_, p)| p.name.clone())
        .collect();

    VfxFacts {
        id: id.to_string(),
        kind: "vfx".to_string(),
        duration: Some(vfx.duration),
        looping: Some(vfx.looping),
        sustain: vfx.sustain,
        element_count: vfx.elements.len(),
        event_count: vfx.events.len(),
        param_count: vfx.params.len(),
        params: vfx.params.clone(),
        events: vfx.events.clone(),
        elements: vfx
            .elements
            .iter()
            .enumerate()
            .map(|(index, e)| {
                let name = |i: usize| vfx.params[i].name.clone();
                ElementFact {
                    index,
                    kind: e.kind.name(),
                    at: e.at,
                    life: e.life,
                    when: e.when.map(name),
                    amount: e.amount.map(name),
                    stretch: e.stretch.map(name),
                    slots: element_slots[index],
                }
            })
            .collect(),
        particle_slot_budget: slot_budget,
        cpu_fallback_reasons: cpu_reasons,
        layered2d_unsupported,
        ui_effect_unsupported: ui_unsupported,
        color_sources,
        unused_params,
        hook_shaders,
        derived_inline_assets,
    }
}

fn facts_from_emitter(bundle: &Bundle, id: &str, em: &Emitter) -> VfxFacts {
    let mut slot_budget = 0u64;
    let mut cpu_reasons = Vec::new();
    let mut layered2d_unsupported = Vec::new();
    let mut ui_unsupported = Vec::new();
    let mut color_sources = Vec::new();
    let mut hook_shaders = Vec::new();
    let mut derived_inline_assets = Vec::new();
    let mut seen = BTreeSet::new();
    inspect_emitter_blob(
        bundle,
        id,
        &mut seen,
        &mut slot_budget,
        &mut cpu_reasons,
        &mut layered2d_unsupported,
        &mut ui_unsupported,
        &mut color_sources,
        &mut hook_shaders,
        &mut derived_inline_assets,
        true,
    );
    VfxFacts {
        id: id.to_string(),
        kind: "particles".to_string(),
        duration: Some(em.data.duration),
        looping: Some(em.data.looping),
        sustain: None,
        element_count: 1,
        event_count: em.data.events.len(),
        param_count: 0,
        params: vec![],
        events: vec![],
        elements: vec![],
        particle_slot_budget: slot_budget,
        cpu_fallback_reasons: cpu_reasons,
        layered2d_unsupported,
        ui_effect_unsupported: ui_unsupported,
        color_sources,
        unused_params: Vec::new(),
        hook_shaders,
        derived_inline_assets,
    }
}

fn facts_from_effect(id: &str, ef: &Effect) -> VfxFacts {
    let mut color_sources = Vec::new();
    if let Some(src) = ef.data.color_source {
        push_unique(&mut color_sources, color_source_label(src));
    }
    let mut hook_shaders = Vec::new();
    for r in &ef.resources {
        if let Resource::Shader(shader_id) = r {
            push_unique(&mut hook_shaders, shader_id.clone());
        }
    }
    VfxFacts {
        id: id.to_string(),
        kind: "effect".to_string(),
        duration: None,
        looping: None,
        sustain: None,
        element_count: 0,
        event_count: 0,
        param_count: 0,
        params: vec![],
        events: vec![],
        elements: vec![],
        particle_slot_budget: 0,
        cpu_fallback_reasons: Vec::new(),
        layered2d_unsupported: Vec::new(),
        ui_effect_unsupported: vec!["effect".to_string()],
        color_sources,
        unused_params: Vec::new(),
        hook_shaders,
        derived_inline_assets: Vec::new(),
    }
}

fn format_human(f: &VfxFacts) -> String {
    let mut out = String::new();
    let _ = writeln!(out, "vfx: {} ({})", f.id, f.kind);
    if let Some(d) = f.duration {
        let _ = writeln!(
            out,
            "  duration: {d}s, looping: {}, sustain: {:?}",
            f.looping.unwrap_or(false),
            f.sustain
        );
    }
    let _ = writeln!(
        out,
        "  elements: {}, events: {}, params: {}, particle slots: {}",
        f.element_count, f.event_count, f.param_count, f.particle_slot_budget
    );
    for p in &f.params {
        let _ = writeln!(out, "  param {} = {}", p.name, p.default);
    }
    for e in &f.events {
        let _ = writeln!(out, "  event {} at {}s", e.name, e.time);
    }
    for e in &f.elements {
        let _ = write!(
            out,
            "  [{}] {} at {}s, life {}s",
            e.index, e.kind, e.at, e.life
        );
        if let Some(slots) = e.slots {
            let _ = write!(out, ", {slots} slots");
        }
        for (key, value) in [
            ("when", &e.when),
            ("amount", &e.amount),
            ("stretch", &e.stretch),
        ] {
            if let Some(name) = value {
                let _ = write!(out, ", {key}: {name}");
            }
        }
        out.push('\n');
    }
    if !f.cpu_fallback_reasons.is_empty() {
        let _ = writeln!(
            out,
            "  cpuFallbackReasons: {}",
            f.cpu_fallback_reasons.join(", ")
        );
    }
    if !f.layered2d_unsupported.is_empty() {
        let _ = writeln!(
            out,
            "  layered2dUnsupported: {}",
            f.layered2d_unsupported.join(", ")
        );
    }
    if !f.ui_effect_unsupported.is_empty() {
        let _ = writeln!(
            out,
            "  uiEffectUnsupported: {}",
            f.ui_effect_unsupported.join(", ")
        );
    }
    if !f.color_sources.is_empty() {
        let _ = writeln!(out, "  colorSources: {}", f.color_sources.join(", "));
    }
    if !f.unused_params.is_empty() {
        let _ = writeln!(out, "  unusedParams: {}", f.unused_params.join(", "));
    }
    if !f.hook_shaders.is_empty() {
        let _ = writeln!(out, "  hookShaders: {}", f.hook_shaders.join(", "));
    }
    if !f.derived_inline_assets.is_empty() {
        let _ = writeln!(
            out,
            "  derivedInlineAssets: {}",
            f.derived_inline_assets.join(", ")
        );
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    fn init_temp_project(name: &str) -> PathBuf {
        let root =
            std::env::temp_dir().join(format!("og-cli-vfx-inspect-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        std::fs::create_dir_all(root.join("src")).unwrap();
        std::fs::write(root.join("og-project.json"), r#"{"engine":"0.1.1"}"#).unwrap();
        std::fs::write(
            root.join("project.ts"),
            "import {defineProject} from '@origingame/engine/author';\n\
             export default defineProject({id:'vfx-inspect-test',name:'Vfx Inspect',entry:'src/main.ts'});\n",
        )
        .unwrap();
        std::fs::write(root.join("src/main.ts"), "export default {};\n").unwrap();
        root
    }

    #[test]
    fn collect_facts_reports_deterministic_vfx_emitter_and_effect_facts() {
        let root = init_temp_project("facts");
        let write = |rel: &str, text: &str| {
            let p = root.join(rel);
            std::fs::create_dir_all(p.parent().unwrap()).unwrap();
            std::fs::write(p, text).unwrap();
        };
        write(
            "content/fx/hook.ts",
            "import {file} from '@origingame/engine/author';\n\
             export default file.shader({\n\
               code: 'fn surface_color(h: Hook, p: Params, c: vec4<f32>) -> vec4<f32> { return c; }'\n\
             });\n",
        );
        write(
            "content/fx/events_em.ts",
            "import {file} from '@origingame/engine/author';\n\
             export default file.particles({\n\
               maxParticles: 128,\n\
               rate: 20,\n\
               lifetime: [0.5, 0.5],\n\
               events: ['death'],\n\
               color: { kind: 'lookAccent', index: 2 }\n\
             });\n",
        );
        write(
            "content/fx/shared.ts",
            "import {file} from '@origingame/engine/author';\nexport default file.particles({maxParticles:256,rate:20,lifetime:[0.5,0.5]});\n",
        );
        write(
            "content/fx/twice.ts",
            "import {file,ref} from '@origingame/engine/author';\nexport default file.vfx({duration:1,elements:[{node:{kind:'emitter',asset:ref('base/fx/shared')}},{node:{kind:'emitter',asset:ref('base/fx/shared')}}]});\n",
        );
        write(
            "content/fx/pixel.ts",
            "import {file} from '@origingame/engine/author';\nexport default file.vfx2d({recipe:{w:16,h:16,frames:4,layers:[{type:'burst'}]}});\n",
        );
        write(
            "content/fx/sprite.ts",
            "import {file,ref} from '@origingame/engine/author';\nexport default file.flipbook({texture:ref('base/fx/pixel#sheet'),conform:{kind:'off'},grid:{size:[16,16]},clips:[{name:'pose',frames:['0'],fps:4}]});\n",
        );
        write(
            "content/fx/combo.ts",
            "import {file,ref} from '@origingame/engine/author';\n\
             export default file.vfx({\n\
               duration: 2.0,\n\
               sustain: [0.4, 1.4],\n\
               params: [{ name: 'power', default: 1 }, { name: 'unusedFlag', default: 0 }],\n\
               events: [{ time: 0.2, name: 'start' }, { time: 1.6, name: 'end' }],\n\
               elements: [\n\
                 {\n\
                   amount: 'power',\n\
                   node: {\n\
                     kind: 'emitter',\n\
                     asset: {\n\
                       maxParticles: 64,\n\
                       rate: 20,\n\
                       lifetime: [0.3, 0.3],\n\
                       wind: 0.5,\n\
                       color: { kind: 'lookOutline' }\n\
                     }\n\
                   }\n\
                 },\n\
                 {\n\
                   at: 0.4, life: 1.0,\n\
                   node: {\n\
                     kind: 'mesh',\n\
                     shape: { kind: 'ring' },\n\
                     effect: { shader: ref('base/fx/hook'), color: { kind: 'moodTinted', base: [1,1,1,1], moodWeight: 0.5 } }\n\
                   }\n\
                 },\n\
                 {\n\
                   at: 0.0, life: 1.0,\n\
                   node: { kind: 'beam', to: [0, 3, 0] }\n\
                 }\n\
               ]\n\
             });\n",
        );

        let vfx = collect_facts(&root, "content/fx/combo.ts", false).unwrap();
        assert_eq!(
            collect_facts(&root, "base/fx/twice", true)
                .unwrap()
                .particle_slot_budget,
            512
        );
        assert_eq!(
            collect_facts(&root, "base/fx/pixel", true).unwrap().kind,
            "vfx2d"
        );
        assert!(
            collect_facts(&root, "base/fx/sprite", true)
                .unwrap_err()
                .contains("not a checked file.vfx2d")
        );
        assert_eq!(vfx.id, "base/fx/combo");
        assert_eq!(vfx.kind, "vfx");
        assert_eq!(vfx.duration, Some(2.0));
        assert_eq!(vfx.looping, Some(false));
        assert_eq!(vfx.sustain, Some([0.4, 1.4]));
        assert_eq!(vfx.element_count, 3);
        assert_eq!(vfx.event_count, 2);
        assert_eq!(vfx.param_count, 2);
        assert_eq!(vfx.params[0].default, 1.0);
        assert_eq!(vfx.events[1].name, "end");
        assert_eq!(vfx.elements[0].amount.as_deref(), Some("power"));
        assert!(format_human(&vfx).contains("amount: power"));
        assert_eq!(vfx.particle_slot_budget, 64);
        assert!(vfx.cpu_fallback_reasons.is_empty());
        assert_eq!(vfx.layered2d_unsupported, vec!["emitterNonSprite", "beam"]);
        assert_eq!(vfx.ui_effect_unsupported, vec!["wind", "mesh", "beam"]);
        assert_eq!(vfx.color_sources, vec!["lookOutline", "moodTinted"]);
        assert_eq!(vfx.unused_params, vec!["unusedFlag"]);
        assert_eq!(vfx.hook_shaders, vec!["base/fx/hook"]);
        assert_eq!(
            vfx.derived_inline_assets,
            vec!["base/fx/combo#emitter-0", "base/fx/combo#effect-1"]
        );

        let em = collect_facts(&root, "base/fx/events_em", true).unwrap();
        assert_eq!(em.kind, "particles");
        assert_eq!(em.particle_slot_budget, 128);
        assert_eq!(em.cpu_fallback_reasons, vec!["events"]);
        assert_eq!(em.color_sources, vec!["lookAccent[2]"]);
        assert!(em.ui_effect_unsupported.contains(&"events".to_string()));

        let ef = collect_facts(&root, "base/fx/combo#effect-1", true).unwrap();
        assert_eq!(ef.kind, "effect");
        assert_eq!(ef.hook_shaders, vec!["base/fx/hook"]);
        assert_eq!(ef.color_sources, vec!["moodTinted"]);

        let _ = std::fs::remove_dir_all(&root);
    }
}
