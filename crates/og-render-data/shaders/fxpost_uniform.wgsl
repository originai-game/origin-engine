// The effect passes' uniform (`FxPostUniform`, post.rs): shared by the
// fullscreen effects of fxpost.wgsl and the compute passes over the
// prepass (contact.wgsl, depth_mips.wgsl, gi_denoise.wgsl).
struct FxPost {
  proj: mat4x4<f32>,
  inv_proj: mat4x4<f32>,
  view: mat4x4<f32>,          // world -> view (normals)
  screen: vec4<f32>,          // full-resolution w, h, 1/w, 1/h
  cam: vec4<f32>,             // x: far, y: 1 orthographic, z: near, w: the AO debug views (1: fract(depth), DebugView::AoDepth; 2: AO unblurred, DebugView::AoRaw)
  ao: vec4<f32>,              // x: radius (world), y: intensity, z: the AO targets' divisor (1, or 2 at half resolution), w: the environment's intensity
  ao2: vec4<f32>,             // x: radius per metre of depth (0: fixed), y: 1 screen method, z: the scale GTAO's raw term is stored over (fs_gtao)
  outline_color: vec4<f32>,   // the scene's outline (linear rgb, coverage)
  outline: vec4<f32>,         // x: scene width (0: none), y: depth threshold, z: normal threshold
  lines: vec4<f32>,           // the style's lines on folds: x: their share of its line's width (0: none), y: its outline distance (0: constant), z: its line's width
  dof: vec4<f32>,             // x: focus distance, y: focus range, z: max blur (full-res px), w: falloff
  dof2: vec4<f32>,            // x: taps, y: tilt-shift band (0 by depth), z: what the lit image's alpha is times to be the tone-mapped fraction (drawn-as-given pixels stay sharp; 0: none)
  mb: vec4<f32>,              // x: shutter, y: samples, z: max px, w: as dof2.z
  bands: vec4<f32>,           // x: depth bands (0: none), y: near, z: far, w: flatten
  bands_near: vec4<f32>,      // the nearest band's colour (linear)
  bands_far: vec4<f32>,       // the farthest band's colour (linear)
  blur: vec4<f32>,            // the screen blur: x kind (0 off, 1 zoom, 2 spin, 3 directional), y strength, zw centre (uv)
  blur2: vec4<f32>,           // x: taps, yz: directional's offset (uv) at t = 1
  gi0: vec4<f32>,             // screen-space GI (ssgi.wgsl): x max distance, y thickness, z intensity (0: off), w steps
  gi1: vec4<f32>,             // x: rays, y: the noise's frame (ssgi.rs noise_offset), z: 1 with last frame's lit image (tex_a), w: the occlusion from 0 the rays, 1 GTAO, 2 SSAO
  gi2: vec4<f32>,             // x: the exposure: 0 manual, 1 auto, 2 auto and the frame before's lost, yz: current raster -> previous lit UV offset (apart from velocity), w: 1 when the denoiser's history is last frame's (gi_denoise.wgsl)
  // Fog of war (post/sight.rs): row 0 the map's min corner in its plane
  // (from the frame's origin) and 1 over its extent, row 1 the unseen's
  // colour and how much of the scene shows where it is only explored, row
  // 2 x: 1 drawn, y: 1 the x, y plane (0: the ground, x and z).
  sight: array<vec4<f32>, 3>,
  // Screen-space contact shadows (contact.wgsl): rows 0 to 2 the contact
  // lights' view-space positions, row 3 the sun's (a point far along its
  // direction; w the frame's tag in the masks' keys, 0: not drawn), row 4
  // Bend's x surface thickness, y bilinear threshold, z shadow contrast, w
  // sample count.
  contact: array<vec4<f32>, 5>,
  // Previous frame's unjittered view-projection applied to current view space
  // (`prev_view_proj * inv_view`) for camera-pan motion vectors on sky/water.
  prev_from_view: mat4x4<f32>,
  // xy: the jitter the prepass was drawn at (scene pixels, y down) in the
  // passes after TAA, which read the image it resolved; 0 before it. z: in the passes before TAA, the frames drawn
  // since the last capture, of 64 (as frame.wgsl `drawn.w`).
  jitter: vec4<f32>,
  // The exposure the lit image holds its radiance in (frame.wgsl `exposed`; post/pre_exposure.rs copies the frame's
  // in): x the scale, y its inverse, z the inverse of the frame before's, w `unmetered`'s. A colour a pass draws into the
  // lit image is multiplied by x.
  exposure: vec4<f32>,
};
