#![og::part(ui)]

/// A custom UI material resource (a `file.uiMaterial` declaration) from og.load.uiMaterial.
#[og::handle]
pub struct UiMaterial;

/// A UiMaterial handle field (0 is none): a UI material handle og.load.uiMaterial answered.
#[og::column(array = Uint32Array, stride = 2, value = UiMaterial)]
pub struct UiMaterial;
