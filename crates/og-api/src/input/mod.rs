//! Pure input protocol vocabulary shared across L2 domain crates (`og-input`,
//! `og-probe`, `og-ui-next`) and `og-runtime` with zero domain-to-domain edges.

pub mod keys;

pub use keys::{KEY_CODES, KEY_SET_BITS, key_for_char, key_index};

mod injected;

pub use injected::InjectedInput;

/// The most pointers held at once (`og.Pointers`): ids 0 to 4.
pub const MAX_POINTERS: usize = 5;
/// The most gamepads read at once (`og.Gamepad`): pads 0 to 7.
pub const MAX_GAMEPADS: usize = 8;
/// The raw buttons a host sends (more are dropped).
pub const RAW_BUTTONS: usize = 24;
/// The raw axes a host sends, hat 0 apart (more are dropped).
pub const RAW_AXES: usize = 8;

/// Standard-mapping buttons (W3C Gamepad `standard` layout), by index.
pub const GAMEPAD_BUTTONS: [&str; 17] = [
    "a",
    "b",
    "x",
    "y",
    "leftBumper",
    "rightBumper",
    "leftTrigger",
    "rightTrigger",
    "back",
    "start",
    "leftStick",
    "rightStick",
    "up",
    "down",
    "left",
    "right",
    "home",
];

/// The index of a standard-mapping button name ([`GAMEPAD_BUTTONS`]).
pub fn gamepad_button(name: &str) -> Option<usize> {
    GAMEPAD_BUTTONS.iter().position(|n| *n == name)
}

/// Quantizes a sub-tick offset in `[-1.0, 1.0]` to Q15 fixed-point (`i16`).
#[inline]
pub fn quantize_subtick(at: f32) -> i16 {
    if !at.is_finite() {
        return 0;
    }
    (at.clamp(-1.0, 1.0) * 32767.0).round() as i16
}

/// Dequantizes a Q15 fixed-point sub-tick offset back to `[-1.0, 1.0]`.
#[inline]
pub fn dequantize_subtick(q15: i16) -> f32 {
    f32::from(q15) / 32767.0
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum KeyAction {
    /// Down, then up on the next tick.
    Press,
    /// Held down until an up.
    Down,
    /// Released.
    Up,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum PointerAction {
    /// Down, then up on the next tick, at the point.
    Click,
    Move,
    Down,
    Up,
}

/// A physical pointer button; `None` is a hover move.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum PointerButton {
    None,
    Left,
    Middle,
    Right,
}

impl PointerButton {
    /// Every button, in variant order (the IDL's `PointerButton`).
    pub const ALL: [PointerButton; 4] = [
        PointerButton::None,
        PointerButton::Left,
        PointerButton::Middle,
        PointerButton::Right,
    ];

    /// The variant names, by index: the `variants` of the events' `button` enum field.
    pub const NAMES: [&'static str; 4] = ["none", "left", "middle", "right"];

    /// Its bit in `og.Input::buttons`: left 1, middle 2, right 4, none 0.
    pub fn bit(self) -> u32 {
        match self {
            PointerButton::None => 0,
            PointerButton::Left => 1,
            PointerButton::Middle => 2,
            PointerButton::Right => 4,
        }
    }

    /// Its variant index (none 0, left 1, middle 2, right 3).
    pub fn index(self) -> u32 {
        match self {
            PointerButton::None => 0,
            PointerButton::Left => 1,
            PointerButton::Middle => 2,
            PointerButton::Right => 3,
        }
    }

    /// The button of a variant index.
    pub fn from_index(index: u32) -> Option<PointerButton> {
        PointerButton::ALL.get(index as usize).copied()
    }

    /// Its IDL name: `none`, `left`, `middle`, `right`.
    pub fn name(self) -> &'static str {
        PointerButton::NAMES[self.index() as usize]
    }

    /// The button an IDL name names.
    pub fn from_name(name: &str) -> Option<PointerButton> {
        PointerButton::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| PointerButton::ALL[i])
    }
}

/// Modifier keys held during a key event.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Modifiers {
    pub alt: bool,
    pub control: bool,
    /// Command on macOS, the Windows key on Windows.
    pub platform: bool,
    pub shift: bool,
}

/// The order a raw pad's buttons and axes follow: who listed them.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash)]
pub enum PadLayout {
    #[default]
    Standard,
    Web,
    Linux,
    Windows,
    Mac,
    XInput,
}

impl PadLayout {
    pub const ALL: [PadLayout; 6] = [
        PadLayout::Standard,
        PadLayout::Web,
        PadLayout::Linux,
        PadLayout::Windows,
        PadLayout::Mac,
        PadLayout::XInput,
    ];
    const NAMES: [&'static str; 6] = ["standard", "web", "linux", "windows", "macos", "xinput"];
    /// The database's `platform:` value for each.
    pub const PLATFORMS: [&'static str; 6] = ["", "Web", "Linux", "Windows", "Mac OS X", "XInput"];

    pub fn name(self) -> &'static str {
        Self::NAMES[self as usize]
    }

    pub fn from_name(n: &str) -> Option<PadLayout> {
        Self::ALL.into_iter().find(|l| l.name() == n)
    }

    pub fn index(self) -> u32 {
        self as u32
    }

    pub fn from_index(i: u32) -> Option<PadLayout> {
        Self::ALL.get(i as usize).copied()
    }

    pub fn from_platform(p: &str) -> Option<PadLayout> {
        Self::ALL
            .into_iter()
            .find(|l| *l != PadLayout::Standard && Self::PLATFORMS[*l as usize] == p)
    }
}

/// One pad as its host reads it, before any mapping.
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct RawPad {
    /// Its slot, 0 to 7.
    pub pad: u32,
    pub connected: bool,
    pub layout: PadLayout,
    /// SDL's GUID: bus, CRC, vendor, product and version (little-endian).
    pub guid: [u8; 16],
    /// Each button's value, 0 to 1.
    pub buttons: [f32; RAW_BUTTONS],
    /// Each axis, -1 to 1 (a trigger on an axis rests at -1).
    pub axes: [f32; RAW_AXES],
    /// Hat 0's held directions: 1 up, 2 right, 4 down, 8 left.
    pub hat: u8,
}

impl RawPad {
    /// SDL's GUID of a USB pad from its vendor and product ids.
    pub fn usb_guid(vendor: u16, product: u16) -> [u8; 16] {
        let mut g = [0u8; 16];
        g[0] = 0x03;
        g[4..6].copy_from_slice(&vendor.to_le_bytes());
        g[8..10].copy_from_slice(&product.to_le_bytes());
        g
    }

    /// A pad in the standard layout: `buttons` a mask of GAMEPAD_BUTTONS,
    /// the sticks y down, the analog triggers.
    pub fn standard(pad: u32, buttons: u32, sticks: [f32; 4], triggers: [f32; 2]) -> RawPad {
        let mut raw = RawPad {
            pad,
            connected: true,
            ..RawPad::default()
        };
        for (i, b) in raw
            .buttons
            .iter_mut()
            .enumerate()
            .take(GAMEPAD_BUTTONS.len())
        {
            *b = f32::from(u8::from(buttons & (1 << i) != 0));
        }
        raw.buttons[6] = raw.buttons[6].max(triggers[0]);
        raw.buttons[7] = raw.buttons[7].max(triggers[1]);
        raw.axes[..4].copy_from_slice(&sticks);
        raw
    }

    /// Its vendor id (0 when its GUID does not carry one).
    pub fn vendor(&self) -> u16 {
        u16::from_le_bytes([self.guid[4], self.guid[5]])
    }

    /// Every value is finite and the slot is a pad's.
    pub fn is_valid(&self) -> bool {
        (self.pad as usize) < MAX_GAMEPADS
            && self.buttons.iter().chain(&self.axes).all(|v| v.is_finite())
    }
}

/// What an assistive technology asks of one UI control (the `a11y` kind).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum A11yAct {
    Focus,
    Activate,
    Increment,
    Decrement,
    Agent,
    Release,
}

impl A11yAct {
    pub const ALL: [A11yAct; 6] = [
        A11yAct::Focus,
        A11yAct::Activate,
        A11yAct::Increment,
        A11yAct::Decrement,
        A11yAct::Agent,
        A11yAct::Release,
    ];
    pub const NAMES: [&'static str; 6] = [
        "focus",
        "activate",
        "increment",
        "decrement",
        "agent",
        "release",
    ];

    pub fn index(self) -> u32 {
        A11yAct::ALL.iter().position(|a| *a == self).unwrap_or(0) as u32
    }

    pub fn from_index(index: u32) -> Option<A11yAct> {
        A11yAct::ALL.get(index as usize).copied()
    }

    pub fn name(self) -> &'static str {
        A11yAct::NAMES[self.index() as usize]
    }

    pub fn from_name(name: &str) -> Option<A11yAct> {
        A11yAct::NAMES
            .iter()
            .position(|n| *n == name)
            .map(|i| A11yAct::ALL[i])
    }
}
