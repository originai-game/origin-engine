use og_api::wire;

/// og.render.rockGeometry's desc as og-shape's [`og_shape::generators::Rock`]
/// (the runtime and the cook build rocks from the same numbers).
pub fn rock(d: &wire::RockGeometryDesc, form: og_core::form::Form) -> og_shape::generators::Rock {
    og_shape::generators::Rock {
        size: d.size.as_dvec3(),
        seed: d.seed,
        jointed: f64::from(d.jointed),
        facets: d.facets,
        anisotropy: f64::from(d.anisotropy),
        dip: f64::from(d.dip),
        strike: f64::from(d.strike),
        ledges: d.ledges,
        ledge_depth: f64::from(d.ledge_depth),
        chips: d.chips,
        chip_size: f64::from(d.chip_size),
        relief: f64::from(d.relief),
        detail: d.detail,
        crease: f64::from(d.crease),
        form,
    }
}
