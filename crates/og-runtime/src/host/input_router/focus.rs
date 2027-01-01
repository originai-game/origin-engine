//! Focus trapping (`<Input>`/`<Chat>`), modal capture, and HUD SDF pointer
//! ownership at the host boundary.

use super::zones::{Taken, take};
use og_core::glam::Vec2;
use og_input::{InjectedInput, InputCaptureMask, KeyAction, PointerAction, PointerButton};
use og_ui_model::{UiCaptureRegion, UiInputSnapshot, UiZoneKind};
use std::collections::BTreeMap;

/// Exclusive owner of a pointer ID from down to up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
#[repr(u8)]
pub enum PointerOwner {
    #[default]
    Unassigned = 0,
    Ui = 1,
    TouchZone = 2,
    World = 3,
    /// A camera's drag, over which nothing is drawn.
    Look = 4,
}

/// Per-event routing decision returned by [`FocusRouter::route_event`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteDecision {
    /// Whose a pointer event is.
    pub owner: PointerOwner,
    /// Whether this event enters the deterministic simulation `World` (`og.Input`).
    pub forward_to_sim: bool,
    /// Whether this event enters the presentation UI input mirror.
    pub forward_to_ui: bool,
    /// Capture channels active due to this event.
    pub capture_mask: InputCaptureMask,
}

/// Tracks per-pointer ownership (`pointer_id -> (owner, node_id)`) and UI focus
/// trapping against the previous frame's [`UiInputSnapshot`].
#[derive(Clone, Debug, Default)]
pub struct FocusRouter {
    pointer_owners: BTreeMap<u32, (PointerOwner, u32)>,
}

impl FocusRouter {
    /// Routes one incoming raw host event against `snapshot`, pointer 0 being
    /// a finger on a `coarse` surface.
    pub fn route_event(
        &mut self,
        snapshot: &UiInputSnapshot,
        event: &InjectedInput,
        coarse: bool,
    ) -> RouteDecision {
        match event {
            InjectedInput::Intent { .. } => RouteDecision {
                owner: PointerOwner::Unassigned,
                forward_to_sim: true,
                forward_to_ui: false,
                capture_mask: InputCaptureMask::NONE,
            },
            InjectedInput::Text { .. } | InjectedInput::A11y { .. } => RouteDecision {
                owner: PointerOwner::Unassigned,
                forward_to_sim: true,
                forward_to_ui: true,
                capture_mask: InputCaptureMask::NONE,
            },
            InjectedInput::Gamepad(_) | InjectedInput::PointerLock { .. } => RouteDecision {
                owner: PointerOwner::Unassigned,
                forward_to_sim: true,
                forward_to_ui: true,
                capture_mask: InputCaptureMask::NONE,
            },
            InjectedInput::Key { action, .. } => {
                if snapshot.text_input_focused && *action != KeyAction::Up {
                    RouteDecision {
                        owner: PointerOwner::Unassigned,
                        forward_to_sim: false,
                        forward_to_ui: true,
                        capture_mask: InputCaptureMask::KEYBOARD,
                    }
                } else {
                    RouteDecision {
                        owner: PointerOwner::Unassigned,
                        forward_to_sim: true,
                        forward_to_ui: true,
                        capture_mask: InputCaptureMask::NONE,
                    }
                }
            }
            InjectedInput::Wheel { x, y, .. } => {
                let captured = snapshot.has_modal || hit_capture_region(snapshot, *x, *y).is_some();
                RouteDecision {
                    owner: PointerOwner::Unassigned,
                    forward_to_sim: !captured,
                    forward_to_ui: true,
                    capture_mask: if captured {
                        InputCaptureMask::WHEEL
                    } else {
                        InputCaptureMask::NONE
                    },
                }
            }
            InjectedInput::Pointer {
                action,
                x,
                y,
                button,
                id,
                ..
            } => {
                let press = *button != PointerButton::None
                    && matches!(action, PointerAction::Down | PointerAction::Click);
                let owner = if press {
                    let owner = owner_at(snapshot, Vec2::new(*x, *y), coarse || *id != 0);
                    if *action == PointerAction::Down {
                        self.pointer_owners.insert(*id, owner);
                    }
                    Some(owner)
                } else if *action == PointerAction::Up {
                    self.pointer_owners.remove(id)
                } else {
                    self.pointer_owners.get(id).copied()
                };
                let owner = owner.map_or(PointerOwner::Unassigned, |(o, _)| o);
                let captured = match owner {
                    PointerOwner::Unassigned => snapshot.has_modal,
                    PointerOwner::World => false,
                    PointerOwner::Ui | PointerOwner::TouchZone | PointerOwner::Look => true,
                };
                RouteDecision {
                    owner,
                    forward_to_sim: !captured,
                    forward_to_ui: true,
                    capture_mask: if captured {
                        InputCaptureMask::POINTER
                    } else {
                        InputCaptureMask::NONE
                    },
                }
            }
        }
    }

    /// The touch control held pointer `id` has, by its place in `snapshot`'s
    /// zones: the one it came down on for as long as that shows, none for a
    /// pointer that came down on the interface.
    pub fn zone_of(
        &self,
        snapshot: &UiInputSnapshot,
        id: u32,
        start: Vec2,
        coarse: bool,
    ) -> Option<usize> {
        let node = match self.pointer_owners.get(&id) {
            Some((PointerOwner::Ui, _)) => return None,
            Some(&(PointerOwner::TouchZone | PointerOwner::Look, node)) => Some(node),
            _ => None,
        };
        node.and_then(|n| snapshot.touch_zones.iter().position(|z| z.node_id == n))
            .or_else(|| match take(snapshot, start, coarse || id != 0) {
                Some(Taken::Zone(k)) => Some(k),
                _ => None,
            })
    }
}

/// Whose a pointer that comes down at `at` is, and on which node.
fn owner_at(snapshot: &UiInputSnapshot, at: Vec2, finger: bool) -> (PointerOwner, u32) {
    match take(snapshot, at, finger) {
        Some(Taken::Zone(k)) => {
            let zone = &snapshot.touch_zones[k];
            let owner = match zone.kind {
                UiZoneKind::Look => PointerOwner::Look,
                _ => PointerOwner::TouchZone,
            };
            (owner, zone.node_id)
        }
        Some(Taken::Region(region)) => (PointerOwner::Ui, region.node_id),
        None if snapshot.has_modal => (PointerOwner::Ui, 0),
        None => (PointerOwner::World, 0),
    }
}

pub(super) fn hit_capture_region(
    snapshot: &UiInputSnapshot,
    x: f32,
    y: f32,
) -> Option<&UiCaptureRegion> {
    for region in &snapshot.capture_regions {
        if region.contains(x, y) {
            return if region.is_spotlight_hole {
                None
            } else {
                Some(region)
            };
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_input::Modifiers;
    use og_ui_model::UiLayer;

    #[test]
    fn focused_text_input_traps_keys_from_simulation_but_lets_keyup_release() {
        let mut focus = FocusRouter::default();
        let snap = UiInputSnapshot {
            text_input_focused: true,
            ..UiInputSnapshot::default()
        };
        let down = InjectedInput::Key {
            key: "KeyW".into(),
            action: KeyAction::Down,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        };
        let up = InjectedInput::Key {
            key: "KeyW".into(),
            action: KeyAction::Up,
            modifiers: Modifiers::default(),
            subtick_q15: 0,
        };
        let d1 = focus.route_event(&snap, &down, true);
        assert!(!d1.forward_to_sim);
        assert!(d1.forward_to_ui);
        assert!(d1.capture_mask.contains(InputCaptureMask::KEYBOARD));

        let d2 = focus.route_event(&snap, &up, true);
        assert!(d2.forward_to_sim);
        assert!(d2.forward_to_ui);
    }

    #[test]
    fn hud_button_captures_pointer_until_release_while_world_click_passes_through() {
        let mut focus = FocusRouter::default();
        let snap = UiInputSnapshot {
            capture_regions: vec![UiCaptureRegion {
                node_id: 7,
                layer: UiLayer::Hud,
                rect: [10.0, 10.0, 100.0, 40.0],
                clip: [0.0, 0.0, 800.0, 600.0],
                inv_xf: UiCaptureRegion::IDENTITY_INV_XF,
                radius: [0.0; 4],
                corner_shape: 0,
                is_spotlight_hole: false,
                reach: [0.0; 4],
                zones_below: 0,
            }],
            ..UiInputSnapshot::default()
        };

        // Click inside HUD button: captured from sim for entire down..move..up gesture.
        let hud_down = InjectedInput::Pointer {
            action: PointerAction::Down,
            x: 50.0,
            y: 25.0,
            button: PointerButton::Left,
            id: 0,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        };
        let hud_drag_out = InjectedInput::Pointer {
            action: PointerAction::Move,
            x: 400.0,
            y: 300.0,
            button: PointerButton::None,
            id: 0,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        };
        let hud_up = InjectedInput::Pointer {
            action: PointerAction::Up,
            x: 400.0,
            y: 300.0,
            button: PointerButton::Left,
            id: 0,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        };
        assert!(!focus.route_event(&snap, &hud_down, true).forward_to_sim);
        assert!(!focus.route_event(&snap, &hud_drag_out, true).forward_to_sim);
        assert!(!focus.route_event(&snap, &hud_up, true).forward_to_sim);

        // Click on empty canvas passes straight to simulation.
        let world_down = InjectedInput::Pointer {
            action: PointerAction::Down,
            x: 400.0,
            y: 300.0,
            button: PointerButton::Left,
            id: 0,
            movement_x: 0.0,
            movement_y: 0.0,
            subtick_q15: 0,
        };
        assert!(focus.route_event(&snap, &world_down, true).forward_to_sim);
    }
}
