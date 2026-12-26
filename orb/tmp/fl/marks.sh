for h in 516cbf17a2 2afe761605 4f9e72692f 336087206b 53e9fc101c f3cc9cb2d1 1cacb7e6cb 2a9592e1a5 9aba119465 8af71107cb a2a78d384f; do
 git show $h:crates/og-render/src/systems/water/pipelines.rs | grep -c '^    .concat()$'
 git show $h:crates/og-render-data/shaders/water_surface.wgsl | grep -n "return WaterShade(apply_fog(color, p)"
done
