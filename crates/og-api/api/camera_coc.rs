#![og::part(camera)]

/// Maximum distinct primitive CoC sources in an interrupted camera blend; identical sources coalesce before overflow selection.
pub const MAX_CAMERA_COC_SOURCES: u32 = 4;

/// A camera CoC blend exceeded MAX_CAMERA_COC_SOURCES after identical-source coalescing. The lowest-weight primitive was dropped and survivors renormalised, producing a defined step rather than fitting a curve. CameraBrain also retains the latest drop and total count for probe and dump.
#[og::event]
pub struct CameraCocDropped {
    /// Dropped primitive: focal length mm (0: artistic), fitted gate height / zoom mm, aperture, focus distance m, focus range m, falloff, radius cap / output height, tilt half-height, pre-renormalisation weight.
    pub source: List<f32, 9>,
    /// The fixed simulation frame (tick) when the camera evaluated the drop, not a wall-clock or display-frame counter.
    pub frame: u32,
    /// CameraBrain's cumulative drop count, including this event.
    pub count: u32,
}
