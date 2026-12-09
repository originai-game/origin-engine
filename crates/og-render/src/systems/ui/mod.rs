//! The UI over the finished frame: the overlay's screen sprites and text
//! ([`crate::Overlay`], `overlay.rs`) and og-ui's paint arena, drawn by the
//! paint pass ([`paint`], og-ui-paint) with its groups' layers, filters and
//! materials (built-in, or a scene's [`UiMaterialShader`]).

pub use og_ui_paint::filter;
pub(crate) mod overlay;
pub(crate) use og_ui_paint as paint;

pub use og_draw::ui::*;

pub use og_render_data::ui::*;

impl crate::RenderScene {
    /// Adds a custom UI material, which a paint group draws through
    /// ([`og_draw::paint::PaintMaterial::custom`]).
    pub fn add_ui_material(&mut self, material: UiMaterialShader) -> UiMaterialHandle {
        self.ui.ui_materials.push(material);
        UiMaterialHandle(self.ui.ui_materials.len() as u32 - 1)
    }
}

/// The system's modules for [`crate::shader_sources`]: a label and its WGSL.
pub(crate) fn shader_sources(add: &mut dyn FnMut(&str, String)) {
    add("overlay", crate::overlay::overlay_source());
    add("ui paint", crate::ui::paint::source());
    add("ui bloom", crate::ui::paint::bloom_source());
    add("ui filter", crate::ui::filter::source());
    // The materials a paint group draws through: the built-in ones and a
    // custom one's.
    add("ui builtin materials", ui_builtin_module_source());
    add(
        "ui material (duotone)",
        ui_material_module_source(&example_ui_material()),
    );
}

/// The paint module compiled only when [`crate::Caps::VERTEX_STORAGE`] is
/// present: its vertex stage reads the quads from their storage buffer.
pub(crate) fn vertex_storage_shader_sources(out: &mut Vec<crate::ShaderSource>) {
    out.push(crate::ShaderSource::with_caps(
        "ui paint (vertex storage)",
        crate::ui::paint::source_with(true),
        crate::Caps::VERTEX_STORAGE,
    ));
}
