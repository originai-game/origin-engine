//! The UI domain owns layout fields; the project graph owns reference identity.
use super::super::ContentRef;
use og_core::reflect::source::InputSchema;
use std::sync::OnceLock;

pub type LayoutInput = og_ui_next::layout::LayoutInput<ContentRef>;

pub fn schema() -> &'static InputSchema<LayoutInput> {
    static SCHEMA: OnceLock<InputSchema<LayoutInput>> = OnceLock::new();
    SCHEMA.get_or_init(|| InputSchema::new().expect("UI layout input schema"))
}
