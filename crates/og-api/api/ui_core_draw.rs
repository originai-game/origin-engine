#![og::part(ui)]

/// A cooked SVG subset from a TS file.vector declaration, loaded by og.load.vector.
#[og::handle]
pub struct VectorArt;

/// A custom UI material resource (a `file.uiMaterial` declaration) from og.load.uiMaterial.
#[og::handle]
pub struct UiMaterial;

/// A VectorArt handle field (0 is none): a vector handle og.load.vector answered.
#[og::column(array = Uint32Array, stride = 2, value = VectorArt)]
pub struct VectorArt;

/// A UiMaterial handle field (0 is none): a UI material handle og.load.uiMaterial answered.
#[og::column(array = Uint32Array, stride = 2, value = UiMaterial)]
pub struct UiMaterial;
