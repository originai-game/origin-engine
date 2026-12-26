
#[cfg(not(target_arch = "wasm32"))]
#[test]
#[ignore = "diag"]
fn diag_slot() {
    for (thick, wide, shift, rise) in [(0.02f32, 0.1f32, 0.0f32, 0.01f32), (0.02, 0.1, 0.0, 0.025), (0.02, 0.1, 0.0, 0.035), (0.02, 0.1, 0.0125, 0.0), (0.02, 0.1, 0.025, 0.01), (0.02, 0.1, 0.025, 0.025), (0.02, 0.05, 0.0, 0.01), (0.02, 0.05, 0.0, 0.025), (0.02, 0.05, 0.0125, 0.0), (0.02, 0.05, 0.025, 0.01), (0.02, 0.05, 0.025, 0.025), (0.02, 0.025, 0.025, 0.0)] {
        let fluid = VisualFluid {
            key: 1, count: 20_000, centre: Vec3::new(0.0, rise + 0.2, 0.0), size: Vec3::new(0.96, 0.3, 0.96),
            bounds: Vec3::new(1.0, 2.0, 1.0), cell: 0.05, max_count: 20_000, ..Default::default()
        };
        let half = |s: f32| {
            let (a, b) = (0.5 * wide, 1.0);
            SceneCollider::Box {
                transform: glam::Mat4::from_translation(Vec3::new(s * 0.5 * (a + b) + shift, rise - 0.5 * thick, 0.0)),
                half_extents: Vec3::new(0.5 * (b - a), 0.5 * thick, 1.0),
            }
        };
        let parcels = parcels_after(fluid, 90, |_| Vec3::ZERO, |_| (vec![half(-1.0), half(1.0)], Vec::new()));
        let under = parcels.iter().filter(|p| p[1] < rise - 0.5 * thick).count() as f32 / parcels.len() as f32;
        let k = 0.6 * wide * (9.81f32 / 0.6).sqrt() * 1.5;
        println!("thick {thick} wide {wide} shift {shift} rise {rise}: {under:.3} ({:.3})", 1.0 - (1.0 - k).powi(2));
    }
}
