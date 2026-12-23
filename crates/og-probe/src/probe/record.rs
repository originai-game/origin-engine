//! What `og render` needs of the probe: the frame the
//! host drew last, read every frame without the `capture` round trip.

use super::Probe;
use crate::frame::Rgba;

impl Probe {
    /// The frame the host's loop drew last ([`crate::Capture::frame`]);
    /// `None` without a renderer or before the first frame.
    pub fn frame_rgba(&mut self) -> Option<Rgba> {
        self.host.frame_rgba()
    }
}
