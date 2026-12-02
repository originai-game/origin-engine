// The foam field's side of the water's shaders (foam/mod.rs): the foam at a
// point of the surface, read from the world-space field where it holds the
// point and from its sources of the moment elsewhere, and its pattern.
// PLACEHOLDER BLOCK: the foam field fills it.

struct FoamBlock {
  // x: the field's levels (0: none), yzw unused.
  head: vec4<f32>,
};

// What lays foam down at a pixel now, as the surface shader knows it: the surface's Jacobian (1 flat, under 1 where
// it bunches; a crest folds at 0), the seabed's depth under the point (m; 1e4 without one), the shore trains'
// breaking crest there (0..1, times their strength), a river's whiteness (0..1) and its current's speed (m/s), the
// disturbance's foam (0..1), and the band where the water meets what stands in it (0..1).
struct FoamSources {
  jacobian: f32,
  shore_depth: f32,
  surf: f32,
  white: f32,
  speed: f32,
  stir: f32,
  contact: f32,
};

// The foam at a point: how much lies there (0..1), how old it is (s), the thin film it leaves (0..1).
struct FoamSample {
  cover: f32,
  age: f32,
  lace: f32,
};

// The foam as it looks at a pixel: its opacity, its thickness (0..1), how wet (old, thin, dark) it is, and the slope
// of its bubbles' relief.
struct FoamLook {
  opacity: f32,
  thickness: f32,
  wet: f32,
  bump: vec2<f32>,
};

fn foam_at(p: vec2<f32>, footprint: f32, src: FoamSources) -> FoamSample {
  return FoamSample(max(src.contact, max(src.surf, src.white)), 0.0, 0.0);
}

fn foam_look(p: vec2<f32>, flow: vec2<f32>, footprint: f32, s: FoamSample) -> FoamLook {
  return FoamLook(s.cover, s.cover, 0.0, vec2<f32>(0.0));
}
