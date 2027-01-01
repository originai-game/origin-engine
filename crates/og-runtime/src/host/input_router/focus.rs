//! Focus trapping (`<Input>`/`<Chat>`), modal capture, and HUD SDF pointer
//! ownership at the host boundary.

use og_input::{InjectedInput, InputCaptureMask, KeyAction, PointerAction, PointerButton};
use og_ui_model::{UiInputSnapshot, UiZoneKind};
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
}

/// Per-event routing decision returned by [`FocusRouter::route_event`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct RouteDecision {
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
    /// Routes one incoming raw host event against `snapshot`.
    pub fn route_event(
        &mut self,
        snapshot: &UiInputSnapshot,
        event: &InjectedInput,
    ) -> RouteDecision {
        match event {
            InjectedInput::Intent { .. } => RouteDecision {
                forward_to_sim: true,
                forward_to_ui: false,
                capture_mask: InputCaptureMask::NONE,
            },
            InjectedInput::Text { .. } | InjectedInput::A11y { .. } => RouteDecision {
                forward_to_sim: true,
                forward_to_ui: true,
                capture_mask: InputCaptureMask::NONE,
            },
            InjectedInput::Gamepad(_) | InjectedInput::PointerLock { .. } => RouteDecision {
                forward_to_sim: true,
                forward_to_ui: true,
                capture_mask: InputCaptureMask::NONE,
            },
            InjectedInput::Key { action, .. } => {
                if snapshot.text_input_focused && *action != KeyAction::Up {
                    RouteDecision {
                        forward_to_sim: false,
                        forward_to_ui: true,
                        capture_mask: InputCaptureMask::KEYBOARD,
                    }
                } else {
                    RouteDecision {
                        forward_to_sim: true,
                        forward_to_ui: true,
                        capture_mask: InputCaptureMask::NONE,
                    }
                }
            }
            InjectedInput::Wheel { x, y, .. } => {
                let captured = snapshot.has_modal || hit_capture_region(snapshot, *x, *y).is_some();
                RouteDecision {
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
            } => self.route_pointer(snapshot, *action, *x, *y, *button, *id),
        }
    }

    fn route_pointer(
        &mut self,
        snapshot: &UiInputSnapshot,
        action: PointerAction,
        x: f32,
        y: f32,
        button: PointerButton,
        id: u32,
    ) -> RouteDecision {
        match action {
            PointerAction::Down | PointerAction::Click if button != PointerButton::None => {
                let owner = if snapshot.has_modal {
                    (PointerOwner::Ui, 0)
                } else if let Some(zone_node) = hit_touch_zone(snapshot, x, y) {
                    (PointerOwner::TouchZone, zone_node)
                } else if let Some(ui_node) = hit_capture_region(snapshot, x, y) {
                    (PointerOwner::Ui, ui_node)
                } else {
                    (PointerOwner::World, 0)
                };
                if action == PointerAction::Down {
                    self.pointer_owners.insert(id, owner);
                }
                let captured = matches!(owner.0, PointerOwner::Ui | PointerOwner::TouchZone);
                RouteDecision {
                    forward_to_sim: !captured,
                    forward_to_ui: true,
                    capture_mask: if captured {
                        InputCaptureMask::POINTER
                    } else {
                        InputCaptureMask::NONE
                    },
                }
            }
            PointerAction::Move | PointerAction::Down | PointerAction::Click => {
                let existing = self.pointer_owners.get(&id).map(|(o, _)| *o);
                let captured = match existing {
                    Some(PointerOwner::Ui | PointerOwner::TouchZone) => true,
                    Some(PointerOwner::World) => false,
                    _ => snapshot.has_modal,
                };
                RouteDecision {
                    forward_to_sim: !captured,
                    forward_to_ui: true,
                    capture_mask: if captured {
                        InputCaptureMask::POINTER
                    } else {
                        InputCaptureMask::NONE
                    },
                }
            }
            PointerAction::Up => {
                let prev = self.pointer_owners.remove(&id).map(|(o, _)| o);
                let captured = match prev {
                    Some(PointerOwner::Ui | PointerOwner::TouchZone) => true,
                    Some(PointerOwner::World) => false,
                    _ => snapshot.has_modal,
                };
                RouteDecision {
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
}

fn hit_touch_zone(snapshot: &UiInputSnapshot, x: f32, y: f32) -> Option<u32> {
    snapshot
        .touch_zones
        .iter()
        .rev()
        .find(|z| z.kind != UiZoneKind::Cancel && z.contains(x, y))
        .map(|z| z.node_id)
}

pub(super) fn hit_capture_region(snapshot: &UiInputSnapshot, x: f32, y: f32) -> Option<u32> {
    for region in &snapshot.capture_regions {
        if region.contains(x, y) {
            return if region.is_spotlight_hole {
                None
            } else {
                Some(region.node_id)
            };
        }
    }
    None
}

#[cfg(test)]
mod tests {
    use super::*;
    use og_input::Modifiers;
    use og_ui_model::{UiCaptureRegion, UiLayer};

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
        let d1 = focus.route_event(&snap, &down);
        assert!(!d1.forward_to_sim);
        assert!(d1.forward_to_ui);
        assert!(d1.capture_mask.contains(InputCaptureMask::KEYBOARD));

        let d2 = focus.route_event(&snap, &up);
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
        assert!(!focus.route_event(&snap, &hud_down).forward_to_sim);
        assert!(!focus.route_event(&snap, &hud_drag_out).forward_to_sim);
        assert!(!focus.route_event(&snap, &hud_up).forward_to_sim);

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
        assert!(focus.route_event(&snap, &world_down).forward_to_sim);
    }
}
