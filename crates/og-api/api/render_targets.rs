#![og::part(render)]

/// How a render target's colour is stored.
pub enum RenderTargetFormat {
    /// 8-bit sRGB: the view's finished image (exposed with its camera's exposure and tone mapped with RenderSettings' curve), as a loaded colour texture: a monitor, a minimap, a portrait (show it with an unlit material's map or a sprite).
    ldr,
    /// 16-bit float, linear: the view's radiance before exposure and tone mapping, exposed once with the frame that shows it: a mirror or a portal (show it as a material's emissiveMap with color black).
    hdr,
}

/// A RenderTargetFormat field: the variant's index.
#[og::column(array = Uint32Array, stride = 1, value = RenderTargetFormat)]
pub struct RenderTargetFormat;

/// A texture a camera draws into (og.render.renderTarget), as three.js WebGLRenderTarget.
#[og::handle]
pub struct RenderTarget;

/// A RenderTarget handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = RenderTarget)]
pub struct RenderTarget;

/// A render target's size and storage, as three.js WebGLRenderTarget's width, height, type and depthTexture.
#[og::desc]
pub struct RenderTargetDesc {
    /// Its width in texels.
    #[og::default(512)]
    #[og::min(1)]
    pub width: u32,
    /// Its height in texels.
    #[og::default(512)]
    #[og::min(1)]
    pub height: u32,
    /// How its colour is stored.
    pub format: RenderTargetFormat,
    /// Keep the view's depth too, as a second texture (RenderTargetInfo.depthTexture): linear view depth from near (0) to far (1) in rgb, of the opaque meshes and models, alpha cuts applied (transparent meshes, sprites and particles write none), on every tier (RenderCapabilities.renderTargetDepth).
    pub depth: bool,
}

/// What og.render.renderTarget made.
pub struct RenderTargetInfo {
    /// The target, for CameraView.target and Mirror.target.
    pub target: RenderTarget,
    /// Its colour: any material map, og.Sprite, og.render.sprite or og.ui image shows it, as drawn by the last camera that drew into it (transparent black before).
    pub texture: Texture,
    /// Its depth (RenderTargetDesc.depth); 0 without.
    pub depthTexture: Texture,
    /// Its width in texels.
    pub width: u32,
    /// Its height in texels.
    pub height: u32,
}

/// Make a render target: a texture an og.CameraView or og.Mirror draws into, its colour (RenderTargetInfo.texture) usable by any map, sprite or UI image, as three.js WebGLRenderTarget and its texture. Targets are drawn before the frame, so a material shows this frame's image; one a camera draws while it sees itself (a monitor in the room it films) shows the frame before. Free it with og.render.destroyRenderTarget.
#[og::returns("Refused for a side past RenderCapabilities.maxRenderTargetSize.")]
pub fn renderTarget(
    /// The world whose renderer owns it.
    world: World,
    /// Its size, format and depth.
    desc: RenderTargetDesc,
) -> Result<RenderTargetInfo> {
}

/// Free a render target og.render.renderTarget made, with its colour and depth textures and their GPU attachments. Its handle and its textures' then name nothing and are never given again; a material that sampled its colour draws without it, as with a released texture. Not in a snapshot: restoring one taken before the free does not bring it back, and an og.CameraView or og.Mirror that names it then draws nothing. Call it between ticks, after despawning or re-pointing what draws into it or shows its textures.
#[og::aliases("free render target, dispose render target, WebGLRenderTarget.dispose")]
#[og::returns(
    "Refused for an unknown or destroyed target, inside a system, or while a record still names it or its textures (the refusal names the record)."
)]
pub fn destroyRenderTarget(
    /// The world whose renderer owns it.
    world: World,
    /// The target (RenderTargetInfo.target).
    target: RenderTarget,
) -> Result<Void> {
}

/// A secondary camera, as three.js's setRenderTarget or setViewport: it draws the scene from the entity's MatrixWorld (looking down its local -Z) into a render target, or without one into a viewport rect over the finished image and under the UI. Views draw lowest order first, all before the frame.
/// It draws what the main camera draws on its own layers. An ldr target and a viewport carry its exposure and the frame's tone curve; an hdr target carries linear radiance. Neither runs the frame's post effects; screen sprites, the UI, debug draw, trails and 2D fluids stay on the main frame.
#[og::aliases("picture-in-picture, rear-view mirror, split screen, second camera, minimap camera")]
#[og::component]
pub struct CameraView {
    /// The target it draws into; 0 draws into the viewport rect of the frame.
    pub target: RenderTarget,
    /// The viewport's left edge, as a fraction of the frame's width (without a target).
    #[og::min(0)]
    #[og::max(1)]
    pub viewportX: f32,
    /// The viewport's top edge, as a fraction of the frame's height.
    #[og::min(0)]
    #[og::max(1)]
    pub viewportY: f32,
    /// The viewport's width, as a fraction of the frame's.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub viewportWidth: f32,
    /// The viewport's height, as a fraction of the frame's.
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(1)]
    pub viewportHeight: f32,
    /// The vertical field of view, as og.Camera.fov.
    #[og::default(50)]
    #[og::min(1)]
    #[og::max(179)]
    #[og::unit(deg)]
    #[og::tunable]
    pub fov: f32,
    /// The near clipping plane.
    #[og::default(0.1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub near: f32,
    /// The far clipping plane.
    #[og::default(2000)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub far: f32,
    /// The zoom factor, as og.Camera.zoom.
    #[og::default(1)]
    #[og::min(0.01)]
    #[og::max(100)]
    pub zoom: f32,
    /// An orthographic projection of `height` world units.
    pub orthographic: bool,
    /// The visible world height of the orthographic projection.
    #[og::default(10)]
    #[og::min(0.01)]
    #[og::unit(m)]
    pub height: f32,
    /// Its exposure before tone mapping (an ldr target and a viewport).
    #[og::default(1)]
    #[og::min(0)]
    #[og::max(16)]
    #[og::tunable]
    pub exposure: f32,
    /// Three.js layers, as og.Camera.layers: it draws the objects whose layers share a bit with it.
    #[og::default(1)]
    pub layers: u32,
    /// Views draw in ascending order (ties in entity order), all before the frame.
    pub order: i32,
    /// Clear to clearColor instead of drawing the scene's background (sky or colour).
    pub clear: bool,
    /// The linear colour it clears to with clear.
    #[og::default(0, 0, 0)]
    pub clearColor: Color,
    /// Draw once every this many ticks (when the tick is a multiple of it); the target keeps its image between. 0 and 1 draw every frame: a security monitor at 4 costs a quarter.
    #[og::default(1)]
    pub everyTicks: u32,
    /// Whether it draws.
    #[og::default(true)]
    pub active: bool,
}

/// A planar mirror: the main camera reflected in the entity's xy plane (its local +Z the mirror's facing side), drawn into target fitted to a width by height rect centred on the entity, as a mirrored og.CameraView. Give the mirror's mesh (an og.render.planeGeometry of the same size) a material that reads the target: an hdr target as emissiveMap with color black, or an ldr target as an unlit map. Nothing behind the glass is drawn; seen from behind, it draws nothing. It draws the scene a second time at the target's size: a target with as many pixels as the screen costs at least what the screen's own lit pass does (`gpu view-<n>` of `og run --perf`), so give it no more than the glass covers.
#[og::component]
pub struct Mirror {
    /// The target it draws into.
    pub target: RenderTarget,
    /// The mirror's width along the entity's local +X.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub width: f32,
    /// Its height along local +Y.
    #[og::default(1)]
    #[og::min(0.001)]
    #[og::unit(m)]
    pub height: f32,
    /// Three.js layers it reflects, as og.Camera.layers.
    #[og::default(1)]
    pub layers: u32,
    /// Draw once every this many ticks, as CameraView.everyTicks.
    #[og::default(1)]
    pub everyTicks: u32,
    /// Whether it draws.
    #[og::default(true)]
    pub active: bool,
}

/// A custom post pass from og.load.post (a `file.post` declaration): a WGSL `post` function over the lit image and the parameters it reads.
#[og::handle]
pub struct Post;

/// A Post handle field (0 is none).
#[og::column(array = Uint32Array, stride = 2, value = Post)]
pub struct Post;

/// Set a parameter of a custom post pass, by the name its asset declares: a number for float, two to four for vec2, vec3, vec4 and color. Every frame it runs in reads it.
#[og::returns("Refused for a pass not loaded in this world or a parameter it does not declare.")]
pub fn setPostParam(
    /// The world whose renderer owns the pass.
    world: World,
    /// The pass, from og.load.post.
    post: Post,
    /// The parameter's name.
    name: String,
    /// Its value; missing components are 0.
    value: List<f32>,
) -> Result<Void> {
}

/// A custom post pass the device failed to compile.
pub struct PostError {
    /// The pass.
    pub post: Post,
    /// The device's message.
    pub message: String,
}

/// The custom post passes PostEffects.custom names that failed to compile on this device, each skipped (the frame draws as without it). The cook validates every pass for each back end, so this is a device's own refusal.
pub fn postErrors(
    /// The world asked.
    world: World,
) -> List<PostError> {
}
