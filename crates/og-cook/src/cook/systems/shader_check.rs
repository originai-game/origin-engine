//! Material shader validation at cook time (checked TS declarations):
//! the lit shader with a shader's hooks, a post pass and a UI material
//! compiled through naga for every back end, so a broken one is refused
//! with naga's message before it ships. The binary shader payload is
//! og-bundle's (`og_bundle::shader`), which never builds naga.

use super::{
    BlobKind, CookError, Cx, Exec, Job, KindDef, Out, PlanState, Planned, Source, format, stamp,
};
use crate::cook::formats::sdf;
use crate::cook::source_content;
use crate::cook::source_schemas::media::shader as input;
use crate::cook::source_schemas::world::geometry::SdfGeometry;
use crate::format::Area;
use og_render_data::{MaterialShader, ParamKind, ShaderMode, ShaderParam};

mod graph;

fn params(input: Vec<input::Param>) -> Vec<ShaderParam> {
    use input::Param::*;
    input
        .into_iter()
        .map(|p| {
            let (name, kind, default) = match p {
                Float { name, default } => (
                    name,
                    ParamKind::Float,
                    [default.unwrap_or(0.0), 0.0, 0.0, 0.0],
                ),
                Vec2 { name, default } => {
                    let [x, y] = default.unwrap_or_default();
                    (name, ParamKind::Vec2, [x, y, 0.0, 0.0])
                }
                Vec3 { name, default } | Color { name, default } => {
                    let [x, y, z] = default.unwrap_or_default();
                    (name, ParamKind::Vec3, [x, y, z, 0.0])
                }
                Vec4 { name, default } => (name, ParamKind::Vec4, default.unwrap_or_default()),
            };
            ShaderParam {
                name,
                kind,
                default,
            }
        })
        .collect()
}

/// The same typed shader construction for cook and og check's capability facts.
pub fn material_shader(name: &str, input: input::Shader) -> Result<MaterialShader, String> {
    let params = params(input.params);
    let mode = match input.mode {
        None | Some(input::Mode::Hooks) => ShaderMode::Hooks,
        Some(input::Mode::Sprite) => ShaderMode::Sprite,
        Some(input::Mode::Full { lit }) => ShaderMode::Full { lit },
    };
    let code = match input.code {
        input::Code::Wgsl(code) => code,
        input::Code::Graph(graph) if mode == ShaderMode::Hooks => graph::compile(graph, &params)?,
        input::Code::Graph(_) => return Err("shader graphs require hooks mode".into()),
    };
    let shader = MaterialShader {
        name: name.into(),
        code,
        params,
        mode,
    };
    shader.check()?;
    Ok(shader)
}

/// Compiles a post pass for every back end (naga: WGSL, SPIR-V, MSL, HLSL).
pub fn validate_post(post: &og_render_data::PostShader) -> Result<Vec<String>, String> {
    use naga::back::hlsl;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    let src = og_render_data::post_module_source(post);
    let first = src
        .find(post.code.as_str())
        .map_or(0, |at| src[..at].lines().count());
    let lines = post.code.lines().count();
    let module = naga::front::wgsl::parse_str(&src).map_err(|e| {
        format!(
            "WGSL: {}",
            user_lines(&e.emit_to_string(&src), first, lines)
        )
    })?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map_err(|e| {
            format!(
                "validation: {}",
                user_lines(&e.emit_to_string(&src), first, lines)
            )
        })?;
    naga::back::spv::write_vec(&module, &info, &Default::default(), None)
        .map_err(|e| format!("SPIR-V: {e}"))?;
    let msl = naga::back::msl::Options {
        lang_version: (2, 4),
        ..Default::default()
    };
    naga::back::msl::write_string(&module, &info, &msl, &Default::default())
        .map_err(|e| format!("MSL: {e}"))?;
    let hlsl_opts = hlsl::Options {
        shader_model: hlsl::ShaderModel::V6_0,
        ..Default::default()
    };
    let mut out = String::new();
    hlsl::Writer::new(&mut out, &hlsl_opts, &hlsl::PipelineOptions::default())
        .write(&module, &info, None)
        .map_err(|e| format!("HLSL: {e}"))?;
    Ok(vec!["SPIR-V, MSL, HLSL".to_string()])
}

/// Compiles a UI material's composite module for every back end.
pub fn validate_ui_material(
    material: &og_render_data::UiMaterialShader,
) -> Result<Vec<String>, String> {
    use naga::back::hlsl;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    let src = og_render_data::ui_material_module_source(material);
    let first = src
        .find(material.code.as_str())
        .map_or(0, |at| src[..at].lines().count());
    let lines = material.code.lines().count();
    let module = naga::front::wgsl::parse_str(&src).map_err(|e| {
        format!(
            "WGSL: {}",
            user_lines(&e.emit_to_string(&src), first, lines)
        )
    })?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map_err(|e| {
            format!(
                "validation: {}",
                user_lines(&e.emit_to_string(&src), first, lines)
            )
        })?;
    naga::back::spv::write_vec(&module, &info, &Default::default(), None)
        .map_err(|e| format!("SPIR-V: {e}"))?;
    // The instance index the UI pass reads needs MSL 2.4 (what wgpu asks of Metal).
    let msl = naga::back::msl::Options {
        lang_version: (2, 4),
        ..Default::default()
    };
    naga::back::msl::write_string(&module, &info, &msl, &Default::default())
        .map_err(|e| format!("MSL: {e}"))?;
    let options = hlsl::Options {
        shader_model: hlsl::ShaderModel::V6_0,
        ..Default::default()
    };
    let mut out = String::new();
    hlsl::Writer::new(&mut out, &options, &hlsl::PipelineOptions::default())
        .write(&module, &info, None)
        .map_err(|e| format!("HLSL: {e}"))?;
    Ok(vec!["SPIR-V, MSL, HLSL".to_string()])
}

/// Validates a material shader attached to an effect material (`file.effect`):
/// refuses non-hooks modes (`sprite`, `full`) and compiles the effect hook
/// module (`og_render_data::effect_hook_module_source`) through naga for WGSL,
/// and SPIR-V / MSL / HLSL.
pub fn validate_effect_shader(shader: &MaterialShader) -> Result<Vec<String>, String> {
    use naga::back::hlsl;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    if shader.mode != ShaderMode::Hooks {
        return Err(format!(
            "effect shader '{}' must use `hooks` mode (not {:?})",
            shader.name, shader.mode
        ));
    }
    let src = og_render_data::effect_hook_module_source(shader);
    let first = src
        .find(shader.code.as_str())
        .map_or(0, |at| src[..at].lines().count());
    let lines = shader.code.lines().count();
    let module = naga::front::wgsl::parse_str(&src).map_err(|e| {
        format!(
            "effect shader '{}' WGSL: {}",
            shader.name,
            user_lines(&e.emit_to_string(&src), first, lines)
        )
    })?;
    let info = Validator::new(ValidationFlags::all(), Capabilities::all())
        .validate(&module)
        .map_err(|e| {
            format!(
                "effect shader '{}' validation: {}",
                shader.name,
                user_lines(&e.emit_to_string(&src), first, lines)
            )
        })?;
    let (module, info) = naga::back::pipeline_constants::process_overrides(
        &module,
        &info,
        None,
        &Default::default(),
    )
    .map_err(|e| format!("effect shader '{}' overrides: {e}", shader.name))?;
    naga::back::spv::write_vec(&module, &info, &Default::default(), None)
        .map_err(|e| format!("effect shader '{}' SPIR-V: {e}", shader.name))?;
    let msl = naga::back::msl::Options {
        lang_version: (2, 4),
        ..Default::default()
    };
    naga::back::msl::write_string(&module, &info, &msl, &Default::default())
        .map_err(|e| format!("effect shader '{}' MSL: {e}", shader.name))?;
    let hlsl_opts = hlsl::Options {
        shader_model: hlsl::ShaderModel::V6_0,
        ..Default::default()
    };
    let mut out = String::new();
    hlsl::Writer::new(&mut out, &hlsl_opts, &hlsl::PipelineOptions::default())
        .write(&module, &info, None)
        .map_err(|e| format!("effect shader '{}' HLSL: {e}", shader.name))?;
    Ok(vec!["SPIR-V, MSL, HLSL".to_string()])
}

/// Compiles the lit shader with `shader`'s hooks for every back end.
pub fn validate_shader(shader: &MaterialShader) -> Result<Vec<String>, String> {
    use naga::back::hlsl;
    use naga::back::pipeline_constants::process_overrides;
    use naga::valid::{Capabilities, ValidationFlags, Validator};
    type Source = fn(&MaterialShader) -> String;
    // A sprite shader runs only in the sprite module. A hooks shader is
    // checked as a mesh draws it: on a sprite, one calling a lit-only
    // helper draws plain (og-render sprite_hooks.rs).
    // The renderer builds its shadow casters' module too, for a shader only
    // an effect names as well: one that does not compile there loses the
    // device in the game.
    let modules: &[(&str, Source)] = match shader.mode {
        ShaderMode::Sprite => &[("", og_render_data::sprite_module_source)],
        _ => &[
            ("", og_render_data::lit_module_source),
            (
                " in the shadow pass, which knows the hook's own arguments (its clock is `h.time`) and the noise and hook_ functions, not `frame`",
                og_render_data::shadow_module_source,
            ),
        ],
    };
    let hlsl_opts = hlsl::Options {
        shader_model: hlsl::ShaderModel::V6_0,
        ..Default::default()
    };
    for (place, source) in modules {
        let src = source(shader);
        let first = src
            .find(shader.code.as_str())
            .map_or(0, |at| src[..at].lines().count());
        let lines = shader.code.lines().count();
        let module = naga::front::wgsl::parse_str(&src).map_err(|e| {
            format!(
                "WGSL{place}: {}",
                user_lines(&e.emit_to_string(&src), first, lines)
            )
        })?;
        let info = Validator::new(ValidationFlags::all(), Capabilities::all())
            .validate(&module)
            .map_err(|e| {
                format!(
                    "validation{place}: {}",
                    user_lines(&e.emit_to_string(&src), first, lines)
                )
            })?;
        for effects in [1.0, 0.0] {
            let mut constants = naga::back::PipelineConstants::default();
            // The lit modules' (a shadow module has none).
            if module
                .overrides
                .iter()
                .any(|(_, o)| o.name.as_deref() == Some("EFFECTS"))
            {
                constants.insert("EFFECTS".to_string(), effects);
            }
            let (module, info) = process_overrides(&module, &info, None, &constants)
                .map_err(|e| format!("overrides: {e}"))?;
            naga::back::spv::write_vec(&module, &info, &Default::default(), None)
                .map_err(|e| format!("SPIR-V: {e}"))?;
            // MSL 2.4, what wgpu asks of Metal: the order-independent
            // transparency's entry points write the arena (group 0 binding
            // 12) from the fragment stage, which MSL before 1.2 refuses.
            let msl = naga::back::msl::Options {
                lang_version: (2, 4),
                ..Default::default()
            };
            naga::back::msl::write_string(&module, &info, &msl, &Default::default())
                .map_err(|e| format!("MSL: {e}"))?;
            let mut out = String::new();
            hlsl::Writer::new(&mut out, &hlsl_opts, &hlsl::PipelineOptions::default())
                .write(&module, &info, None)
                .map_err(|e| format!("HLSL: {e}"))?;
        }
    }
    Ok(vec!["SPIR-V, MSL, HLSL".to_string()])
}

/// naga's report with `wgsl:<line>` locations inside the hooks (lines
/// `first + 1 ..= first + lines` of the composed shader) given as lines of
/// the hooks code, `hooks:<line>`.
fn user_lines(report: &str, first: usize, lines: usize) -> String {
    let mut out = String::with_capacity(report.len());
    let mut rest = report;
    while let Some(at) = rest.find("wgsl:") {
        out.push_str(&rest[..at]);
        let after = &rest[at + 5..];
        let digits = after.chars().take_while(char::is_ascii_digit).count();
        match after[..digits].parse::<usize>() {
            Ok(line) if line > first && line <= first + lines => {
                out.push_str(&format!("hooks:{}", line - first));
            }
            _ => out.push_str(&rest[at..at + 5 + digits]),
        }
        rest = &after[digits..];
    }
    out.push_str(rest);
    out
}

/// What is wrong with a declaration's WGSL.
pub struct WgslError {
    pub message: String,
    /// The line of the code it names, to be looked for in the files the code is written in.
    pub line: Option<String>,
}

/// Compiles the WGSL that `content` declares, as its cook would, and makes
/// nothing of it: a shader's, a post pass's, a UI material's and that of a
/// model's `sdfGeometry`.
pub fn check_wgsl(content: &source_content::Content) -> Vec<WgslError> {
    fn shapes(value: &serde_json::Value, found: &mut Vec<SdfGeometry>) {
        match value {
            serde_json::Value::Object(map) => {
                if map.get("kind").is_some_and(|k| k == "sdfGeometry")
                    && let Some(d) = map.get("desc")
                    && let Ok(d) = serde_json::from_value(d.clone())
                {
                    found.push(d);
                }
                map.values().for_each(|v| shapes(v, found));
            }
            serde_json::Value::Array(all) => all.iter().for_each(|v| shapes(v, found)),
            _ => {}
        }
    }
    let error = |code: &str, message: String| {
        let line = ["hooks:", "line "].iter().find_map(|mark| {
            let after = &message[message.find(mark)? + mark.len()..];
            let digits = after.chars().take_while(char::is_ascii_digit).count();
            let line = after[..digits].parse::<usize>().ok()?.checked_sub(1)?;
            Some(code.lines().nth(line)?.trim().to_owned())
        });
        WgslError { message, line }
    };
    let name = &content.entry().id;
    let data = content.data();
    let failed = match content.entry().factory.as_str() {
        "shader" => {
            (data.decode_file_value().ok()).and_then(|input| match material_shader(name, input) {
                Err(e) => Some(error("", e)),
                // One an effect names is compiled as an effect's where that is read.
                Ok(shader) => (validate_shader(&shader).err()).map(|e| error(&shader.code, e)),
            })
        }
        "post" => (data.decode_file_value::<input::Post>().ok()).and_then(|input| {
            let post = og_render_data::PostShader {
                name: name.clone(),
                code: input.code,
                params: params(input.params),
            };
            let checked = post.check().and_then(|()| validate_post(&post).map(drop));
            checked.err().map(|e| error(&post.code, e))
        }),
        "ui-material" => (data.decode_file_value::<input::UiMaterial>().ok()).and_then(|input| {
            let material = og_render_data::UiMaterialShader {
                name: name.clone(),
                code: input.code,
                params: params(input.params),
            };
            let checked =
                (material.check()).and_then(|()| validate_ui_material(&material).map(drop));
            checked.err().map(|e| error(&material.code, e))
        }),
        "model" => {
            let mut found = Vec::new();
            if let Ok(value) = data.decode_file_value::<serde_json::Value>() {
                shapes(&value, &mut found);
            }
            return (found.iter())
                .filter_map(|d| Some(error(&d.code, sdf::check(d).err()?)))
                .collect();
        }
        _ => None,
    };
    failed.into_iter().collect()
}

pub(crate) static SHADER: KindDef = KindDef {
    name: "shader",
    extensions: &[],
    by_content: true,
    streams: false,
    plan: plan_shader,
};

fn plan_shader<'a>(
    _cx: &Cx<'a>,
    _state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let st = stamp(&[Area::Shader], &[b"typed shader", &hash]);
    outs.push((
        s.rel.clone(),
        format::Shader::NAME,
        st,
        Box::new(ShaderJob(s)),
    ));
}

/// A shader's one output: its checked WGSL and typed uniforms.
struct ShaderJob<'a>(&'a Source);

impl Job for ShaderJob<'_> {
    fn cook(&self, p: &Planned, _ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let ShaderJob(s) = self;
        let shader = material_shader(&s.rel, s.input().map_err(CookError)?).map_err(CookError)?;
        let compiled = validate_shader(&shader)
            .map_err(|e| CookError(format!("the shader does not compile: {e}")))?;
        let mut w = og_blob::BlobWriter::new(format::Shader::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::ShaderMeta {
                code_bytes: shader.code.len() as u32,
                mode: match shader.mode {
                    ShaderMode::Hooks => 0,
                    ShaderMode::Full { lit: true } => 1,
                    ShaderMode::Full { lit: false } => 2,
                    ShaderMode::Sprite => 3,
                },
            }],
            format::row_hash::<format::ShaderMeta>(),
        );
        crate::shader::write(&mut w, &shader.code, &shader.params);
        Ok((
            w.finish(),
            vec![format!(
                "{} parameter(s); compiled for {}",
                shader.params.len(),
                compiled.join(", ")
            )],
        ))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

pub(crate) static POST: KindDef = KindDef {
    name: "post",
    extensions: &[],
    by_content: true,
    streams: false,
    plan: plan_post,
};

fn plan_post<'a>(
    _cx: &Cx<'a>,
    _state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let st = stamp(&[Area::Shader], &[b"typed post", &hash]);
    outs.push((s.rel.clone(), format::Post::NAME, st, Box::new(PostJob(s))));
}

/// A post pass's one output: its checked WGSL and typed uniforms.
struct PostJob<'a>(&'a Source);

impl Job for PostJob<'_> {
    fn cook(&self, p: &Planned, _ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let PostJob(s) = self;
        let input: input::Post = s.input().map_err(CookError)?;
        let post = og_render_data::PostShader {
            name: s.rel.clone(),
            code: input.code,
            params: params(input.params),
        };
        post.check().map_err(CookError)?;
        let compiled = validate_post(&post)
            .map_err(|e| CookError(format!("the post pass does not compile: {e}")))?;
        let mut w = og_blob::BlobWriter::new(format::Post::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::PostMeta {
                code_bytes: post.code.len() as u32,
            }],
            format::row_hash::<format::PostMeta>(),
        );
        crate::shader::write(&mut w, &post.code, &post.params);
        Ok((
            w.finish(),
            vec![format!(
                "{} parameter(s); compiled for {}",
                post.params.len(),
                compiled.join(", ")
            )],
        ))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

pub(crate) static UI_MATERIAL: KindDef = KindDef {
    name: "ui-material",
    extensions: &[],
    by_content: true,
    streams: false,
    plan: plan_ui_material,
};

fn plan_ui_material<'a>(
    _cx: &Cx<'a>,
    _state: &mut PlanState,
    s: &'a Source,
    hash: [u8; 8],
    outs: &mut Vec<Out<'a>>,
) {
    let st = stamp(&[Area::Shader], &[b"typed ui-material", &hash]);
    outs.push((
        s.rel.clone(),
        format::UiMaterial::NAME,
        st,
        Box::new(UiMaterialJob(s)),
    ));
}

/// A UI material's one output: its checked WGSL and typed uniforms.
struct UiMaterialJob<'a>(&'a Source);

impl Job for UiMaterialJob<'_> {
    fn cook(&self, p: &Planned, _ex: &Exec) -> Result<(Vec<u8>, Vec<String>), CookError> {
        let UiMaterialJob(s) = self;
        let input: input::UiMaterial = s.input().map_err(CookError)?;
        let material = og_render_data::UiMaterialShader {
            name: s.rel.clone(),
            code: input.code,
            params: params(input.params),
        };
        material.check().map_err(CookError)?;
        let compiled = validate_ui_material(&material)
            .map_err(|e| CookError(format!("the UI material does not compile: {e}")))?;
        let mut w = og_blob::BlobWriter::new(format::UiMaterial::type_hash(), p.stamp);
        w.table(
            "meta",
            &[format::UiMaterialMeta {
                code_bytes: material.code.len() as u32,
            }],
            format::row_hash::<format::UiMaterialMeta>(),
        );
        crate::shader::write(&mut w, &material.code, &material.params);
        Ok((
            w.finish(),
            vec![format!(
                "{} parameter(s); compiled for {}",
                material.params.len(),
                compiled.join(", ")
            )],
        ))
    }

    fn action(&self) -> crate::cook::ActionKey {
        crate::cook::ActionKey::source(self.0, false)
    }
}

/// The kinds this module cooks.
pub(crate) static KINDS: &[&KindDef] = &[&SHADER, &POST, &UI_MATERIAL];
