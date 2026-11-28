#![og::part(camera)]

/// The source of a perspective camera's projection and optical effects.
pub enum CameraLensMode {
    /// Use the existing independent artistic parameters.
    artistic,
    /// Use the authored physical lens; incomplete channels keep their artistic projection or disable that physical effect.
    physical,
}

/// A CameraLensMode field.
#[og::column(array = Uint32Array, stride = 1, value = CameraLensMode)]
pub struct CameraLensMode;

/// Fit a sensor to a target aspect without stretching pixels.
pub enum CameraGateFit {
    /// Keep sensor height; width follows the target aspect.
    vertical,
    /// Keep sensor width; height follows the target aspect.
    horizontal,
    /// Crop to fill: use the smaller fitted height.
    fill,
    /// Show the whole gate: use the larger fitted height.
    overscan,
}

/// A CameraGateFit field.
#[og::column(array = Uint32Array, stride = 1, value = CameraGateFit)]
pub struct CameraGateFit;

/// Manual exposure source; existing artistic multipliers remain compensation.
pub enum CameraExposureMode {
    /// Keep existing artistic exposure.
    artistic,
    /// Derive exposure from aperture, shutterSpeed and iso.
    settings,
    /// Use explicit ev100, including zero EV.
    ev100,
}

/// A CameraExposureMode field.
#[og::column(array = Uint32Array, stride = 1, value = CameraExposureMode)]
pub struct CameraExposureMode;

/// The main camera's resolved projection source.
pub enum CameraLensStatus {
    /// The existing fov projection.
    artistic,
    /// A valid physical lens or held lens crossfade.
    physical,
    /// An incomplete physical lens: projection falls back to fov.
    invalid,
    /// Orthographic height owns projection; perspective lens settings are inactive.
    orthographic,
}

/// A CameraLensStatus field.
#[og::column(array = Uint32Array, stride = 1, value = CameraLensStatus)]
pub struct CameraLensStatus;
