//! GPU surfaces: a native surface the app presents to with its own GPU API,
//! from any thread, and the input, cursor and focus it takes. Its native
//! handles are each platform's surface extension's.

use std::collections::HashMap;
use std::sync::Mutex;

use mitsuami::core::{
    Cursor, KeyCode, Modifiers, MouseButton, Point, Prop, Rect, ScrollDelta, SurfaceHandle, SurfaceInput, SurfaceSize,
    UiEvent,
};

use super::*;

/// A GPU surface's native surface, acquired by the app: `MIMI_DEFINE_HANDLE`.
/// It keeps the native surface alive, after its node is gone too, until
/// `mimiReleaseSurface`, so what the app made on it never outlives it. Any
/// thread may use it.
///
/// @parent MimiInstance
#[repr(transparent)]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub struct MimiSurface(pub u64);

/// How large a GPU surface is, in the physical pixels a GPU surface on it
/// is configured with, and their scale (pixels to a point). Empty until
/// it's laid out.
#[repr(C)]
#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct MimiSurfaceSize {
    pub width: u32,
    pub height: u32,
    pub scale: f32,
}

impl From<SurfaceSize> for MimiSurfaceSize {
    fn from(s: SurfaceSize) -> MimiSurfaceSize {
        MimiSurfaceSize { width: s.width, height: s.height, scale: s.scale }
    }
}

/// How large a key code's name is, with its NUL: what
/// `mimiKeyCodeToString`'s buffer holds.
pub const MIMI_MAX_KEY_CODE_STRING_SIZE: usize = 32;

/// Which platform's native surface a GPU surface is: which platform
/// extension's getter gives its handles (`mimiGetWaylandSurfaceROP`…).
pub type MimiSurfacePlatform = i32;
/// One this library doesn't name.
pub const MIMI_SURFACE_PLATFORM_UNKNOWN: MimiSurfacePlatform = 0;
pub const MIMI_SURFACE_PLATFORM_WAYLAND: MimiSurfacePlatform = 1;
pub const MIMI_SURFACE_PLATFORM_XCB: MimiSurfacePlatform = 2;
pub const MIMI_SURFACE_PLATFORM_XLIB: MimiSurfacePlatform = 3;
pub const MIMI_SURFACE_PLATFORM_APPKIT: MimiSurfacePlatform = 4;
pub const MIMI_SURFACE_PLATFORM_WIN32: MimiSurfacePlatform = 5;

/// A key by where it is on the keyboard, whatever the layout says it types:
/// the W3C UI Events `code` names (`KEY_A` is the key right of Caps Lock,
/// also on an AZERTY keyboard).
pub type MimiKeyCode = i32;
/// A key without a name here: the event's `nativeCode` says which.
pub const MIMI_KEY_CODE_UNIDENTIFIED: MimiKeyCode = 0;
pub const MIMI_KEY_CODE_KEY_A: MimiKeyCode = 1;
pub const MIMI_KEY_CODE_KEY_B: MimiKeyCode = 2;
pub const MIMI_KEY_CODE_KEY_C: MimiKeyCode = 3;
pub const MIMI_KEY_CODE_KEY_D: MimiKeyCode = 4;
pub const MIMI_KEY_CODE_KEY_E: MimiKeyCode = 5;
pub const MIMI_KEY_CODE_KEY_F: MimiKeyCode = 6;
pub const MIMI_KEY_CODE_KEY_G: MimiKeyCode = 7;
pub const MIMI_KEY_CODE_KEY_H: MimiKeyCode = 8;
pub const MIMI_KEY_CODE_KEY_I: MimiKeyCode = 9;
pub const MIMI_KEY_CODE_KEY_J: MimiKeyCode = 10;
pub const MIMI_KEY_CODE_KEY_K: MimiKeyCode = 11;
pub const MIMI_KEY_CODE_KEY_L: MimiKeyCode = 12;
pub const MIMI_KEY_CODE_KEY_M: MimiKeyCode = 13;
pub const MIMI_KEY_CODE_KEY_N: MimiKeyCode = 14;
pub const MIMI_KEY_CODE_KEY_O: MimiKeyCode = 15;
pub const MIMI_KEY_CODE_KEY_P: MimiKeyCode = 16;
pub const MIMI_KEY_CODE_KEY_Q: MimiKeyCode = 17;
pub const MIMI_KEY_CODE_KEY_R: MimiKeyCode = 18;
pub const MIMI_KEY_CODE_KEY_S: MimiKeyCode = 19;
pub const MIMI_KEY_CODE_KEY_T: MimiKeyCode = 20;
pub const MIMI_KEY_CODE_KEY_U: MimiKeyCode = 21;
pub const MIMI_KEY_CODE_KEY_V: MimiKeyCode = 22;
pub const MIMI_KEY_CODE_KEY_W: MimiKeyCode = 23;
pub const MIMI_KEY_CODE_KEY_X: MimiKeyCode = 24;
pub const MIMI_KEY_CODE_KEY_Y: MimiKeyCode = 25;
pub const MIMI_KEY_CODE_KEY_Z: MimiKeyCode = 26;
pub const MIMI_KEY_CODE_DIGIT_0: MimiKeyCode = 27;
pub const MIMI_KEY_CODE_DIGIT_1: MimiKeyCode = 28;
pub const MIMI_KEY_CODE_DIGIT_2: MimiKeyCode = 29;
pub const MIMI_KEY_CODE_DIGIT_3: MimiKeyCode = 30;
pub const MIMI_KEY_CODE_DIGIT_4: MimiKeyCode = 31;
pub const MIMI_KEY_CODE_DIGIT_5: MimiKeyCode = 32;
pub const MIMI_KEY_CODE_DIGIT_6: MimiKeyCode = 33;
pub const MIMI_KEY_CODE_DIGIT_7: MimiKeyCode = 34;
pub const MIMI_KEY_CODE_DIGIT_8: MimiKeyCode = 35;
pub const MIMI_KEY_CODE_DIGIT_9: MimiKeyCode = 36;
pub const MIMI_KEY_CODE_BACKQUOTE: MimiKeyCode = 37;
pub const MIMI_KEY_CODE_MINUS: MimiKeyCode = 38;
pub const MIMI_KEY_CODE_EQUAL: MimiKeyCode = 39;
pub const MIMI_KEY_CODE_BRACKET_LEFT: MimiKeyCode = 40;
pub const MIMI_KEY_CODE_BRACKET_RIGHT: MimiKeyCode = 41;
pub const MIMI_KEY_CODE_BACKSLASH: MimiKeyCode = 42;
pub const MIMI_KEY_CODE_SEMICOLON: MimiKeyCode = 43;
pub const MIMI_KEY_CODE_QUOTE: MimiKeyCode = 44;
pub const MIMI_KEY_CODE_COMMA: MimiKeyCode = 45;
pub const MIMI_KEY_CODE_PERIOD: MimiKeyCode = 46;
pub const MIMI_KEY_CODE_SLASH: MimiKeyCode = 47;
pub const MIMI_KEY_CODE_INTL_BACKSLASH: MimiKeyCode = 48;
pub const MIMI_KEY_CODE_INTL_RO: MimiKeyCode = 49;
pub const MIMI_KEY_CODE_INTL_YEN: MimiKeyCode = 50;
pub const MIMI_KEY_CODE_ESCAPE: MimiKeyCode = 51;
pub const MIMI_KEY_CODE_TAB: MimiKeyCode = 52;
pub const MIMI_KEY_CODE_CAPS_LOCK: MimiKeyCode = 53;
pub const MIMI_KEY_CODE_BACKSPACE: MimiKeyCode = 54;
pub const MIMI_KEY_CODE_ENTER: MimiKeyCode = 55;
pub const MIMI_KEY_CODE_SPACE: MimiKeyCode = 56;
pub const MIMI_KEY_CODE_SHIFT_LEFT: MimiKeyCode = 57;
pub const MIMI_KEY_CODE_SHIFT_RIGHT: MimiKeyCode = 58;
pub const MIMI_KEY_CODE_CONTROL_LEFT: MimiKeyCode = 59;
pub const MIMI_KEY_CODE_CONTROL_RIGHT: MimiKeyCode = 60;
pub const MIMI_KEY_CODE_ALT_LEFT: MimiKeyCode = 61;
pub const MIMI_KEY_CODE_ALT_RIGHT: MimiKeyCode = 62;
pub const MIMI_KEY_CODE_META_LEFT: MimiKeyCode = 63;
pub const MIMI_KEY_CODE_META_RIGHT: MimiKeyCode = 64;
pub const MIMI_KEY_CODE_CONTEXT_MENU: MimiKeyCode = 65;
pub const MIMI_KEY_CODE_INSERT: MimiKeyCode = 66;
pub const MIMI_KEY_CODE_DELETE: MimiKeyCode = 67;
pub const MIMI_KEY_CODE_HOME: MimiKeyCode = 68;
pub const MIMI_KEY_CODE_END: MimiKeyCode = 69;
pub const MIMI_KEY_CODE_PAGE_UP: MimiKeyCode = 70;
pub const MIMI_KEY_CODE_PAGE_DOWN: MimiKeyCode = 71;
pub const MIMI_KEY_CODE_ARROW_UP: MimiKeyCode = 72;
pub const MIMI_KEY_CODE_ARROW_DOWN: MimiKeyCode = 73;
pub const MIMI_KEY_CODE_ARROW_LEFT: MimiKeyCode = 74;
pub const MIMI_KEY_CODE_ARROW_RIGHT: MimiKeyCode = 75;
pub const MIMI_KEY_CODE_PRINT_SCREEN: MimiKeyCode = 76;
pub const MIMI_KEY_CODE_SCROLL_LOCK: MimiKeyCode = 77;
pub const MIMI_KEY_CODE_PAUSE: MimiKeyCode = 78;
pub const MIMI_KEY_CODE_NUM_LOCK: MimiKeyCode = 79;
pub const MIMI_KEY_CODE_NUMPAD_0: MimiKeyCode = 80;
pub const MIMI_KEY_CODE_NUMPAD_1: MimiKeyCode = 81;
pub const MIMI_KEY_CODE_NUMPAD_2: MimiKeyCode = 82;
pub const MIMI_KEY_CODE_NUMPAD_3: MimiKeyCode = 83;
pub const MIMI_KEY_CODE_NUMPAD_4: MimiKeyCode = 84;
pub const MIMI_KEY_CODE_NUMPAD_5: MimiKeyCode = 85;
pub const MIMI_KEY_CODE_NUMPAD_6: MimiKeyCode = 86;
pub const MIMI_KEY_CODE_NUMPAD_7: MimiKeyCode = 87;
pub const MIMI_KEY_CODE_NUMPAD_8: MimiKeyCode = 88;
pub const MIMI_KEY_CODE_NUMPAD_9: MimiKeyCode = 89;
pub const MIMI_KEY_CODE_NUMPAD_DIVIDE: MimiKeyCode = 90;
pub const MIMI_KEY_CODE_NUMPAD_MULTIPLY: MimiKeyCode = 91;
pub const MIMI_KEY_CODE_NUMPAD_SUBTRACT: MimiKeyCode = 92;
pub const MIMI_KEY_CODE_NUMPAD_ADD: MimiKeyCode = 93;
pub const MIMI_KEY_CODE_NUMPAD_ENTER: MimiKeyCode = 94;
pub const MIMI_KEY_CODE_NUMPAD_DECIMAL: MimiKeyCode = 95;
pub const MIMI_KEY_CODE_NUMPAD_EQUAL: MimiKeyCode = 96;
pub const MIMI_KEY_CODE_NUMPAD_COMMA: MimiKeyCode = 97;
pub const MIMI_KEY_CODE_KANA_MODE: MimiKeyCode = 98;
pub const MIMI_KEY_CODE_LANG_1: MimiKeyCode = 99;
pub const MIMI_KEY_CODE_LANG_2: MimiKeyCode = 100;
pub const MIMI_KEY_CODE_CONVERT: MimiKeyCode = 101;
pub const MIMI_KEY_CODE_NON_CONVERT: MimiKeyCode = 102;
pub const MIMI_KEY_CODE_F1: MimiKeyCode = 103;
pub const MIMI_KEY_CODE_F2: MimiKeyCode = 104;
pub const MIMI_KEY_CODE_F3: MimiKeyCode = 105;
pub const MIMI_KEY_CODE_F4: MimiKeyCode = 106;
pub const MIMI_KEY_CODE_F5: MimiKeyCode = 107;
pub const MIMI_KEY_CODE_F6: MimiKeyCode = 108;
pub const MIMI_KEY_CODE_F7: MimiKeyCode = 109;
pub const MIMI_KEY_CODE_F8: MimiKeyCode = 110;
pub const MIMI_KEY_CODE_F9: MimiKeyCode = 111;
pub const MIMI_KEY_CODE_F10: MimiKeyCode = 112;
pub const MIMI_KEY_CODE_F11: MimiKeyCode = 113;
pub const MIMI_KEY_CODE_F12: MimiKeyCode = 114;
pub const MIMI_KEY_CODE_F13: MimiKeyCode = 115;
pub const MIMI_KEY_CODE_F14: MimiKeyCode = 116;
pub const MIMI_KEY_CODE_F15: MimiKeyCode = 117;
pub const MIMI_KEY_CODE_F16: MimiKeyCode = 118;
pub const MIMI_KEY_CODE_F17: MimiKeyCode = 119;
pub const MIMI_KEY_CODE_F18: MimiKeyCode = 120;
pub const MIMI_KEY_CODE_F19: MimiKeyCode = 121;
pub const MIMI_KEY_CODE_F20: MimiKeyCode = 122;
pub const MIMI_KEY_CODE_F21: MimiKeyCode = 123;
pub const MIMI_KEY_CODE_F22: MimiKeyCode = 124;
pub const MIMI_KEY_CODE_F23: MimiKeyCode = 125;
pub const MIMI_KEY_CODE_F24: MimiKeyCode = 126;

/// The modifier keys held with an input event. `META` is Command on macOS,
/// the Super (Windows) key elsewhere.
pub type MimiKeyModifierFlags = MimiFlags64;
pub const MIMI_KEY_MODIFIER_SHIFT_BIT: MimiKeyModifierFlags = 0x1;
pub const MIMI_KEY_MODIFIER_CONTROL_BIT: MimiKeyModifierFlags = 0x2;
pub const MIMI_KEY_MODIFIER_ALT_BIT: MimiKeyModifierFlags = 0x4;
pub const MIMI_KEY_MODIFIER_META_BIT: MimiKeyModifierFlags = 0x8;

/// A pointer button, as the platform names it: the primary one is the
/// left one for right-handed users.
pub type MimiMouseButton = i32;
pub const MIMI_MOUSE_BUTTON_PRIMARY: MimiMouseButton = 1;
pub const MIMI_MOUSE_BUTTON_SECONDARY: MimiMouseButton = 2;
pub const MIMI_MOUSE_BUTTON_MIDDLE: MimiMouseButton = 3;
pub const MIMI_MOUSE_BUTTON_BACK: MimiMouseButton = 4;
pub const MIMI_MOUSE_BUTTON_FORWARD: MimiMouseButton = 5;
/// Another: the event's `otherButton` is the platform's number for it.
pub const MIMI_MOUSE_BUTTON_OTHER: MimiMouseButton = 6;

/// How far a scroll went.
pub type MimiScrollUnit = i32;
/// A wheel's notches (fractions, for high-resolution wheels).
pub const MIMI_SCROLL_UNIT_LINES: MimiScrollUnit = 1;
/// A trackpad's (or a precise wheel's) distance, in points.
pub const MIMI_SCROLL_UNIT_POINTS: MimiScrollUnit = 2;

/// The surface exists: get its native handles (through its platform's
/// surface extension) and make the app's GPU surface on it. Sent once,
/// before any `SURFACE_RESIZED`; its size may still be empty.
#[repr(C)]
pub struct MimiEventDataSurfaceReady {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiSurfaceSize,
}

/// The surface's size in pixels, or its scale, changed: configure the GPU
/// surface for it. `mimiGetSurfaceSize` gives it on any thread too.
#[repr(C)]
pub struct MimiEventDataSurfaceResized {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub size: MimiSurfaceSize,
}

/// A key went down, or up, while a surface that takes input had focus. On
/// one that takes text, a key an input method takes for its composition
/// isn't reported: it's the input method's, as in a text field.
#[repr(C)]
pub struct MimiEventDataSurfaceKey {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub keyCode: MimiKeyCode,
    /// The platform's own code for the key: a macOS virtual key code, a
    /// Linux evdev code, a Windows scan code (`0xE0` in the high byte for
    /// extended keys).
    pub nativeCode: u32,
    pub pressed: MimiBool32,
    /// The platform's own repeat of a key held down.
    pub repeat: MimiBool32,
    pub modifiers: MimiKeyModifierFlags,
    /// On a surface that takes text, what the key typed, with Shift, Caps
    /// Lock, AltGr or Option and a dead key composed in; NULL for a key
    /// that types nothing, a release, or a surface that doesn't take text.
    /// It lives until the callback returns.
    ///
    /// @optional
    pub text: *const c_char,
    /// The character the key types with no modifiers held, in the
    /// keyboard's layout (what a shortcut names it by), as a Unicode code
    /// point; 0 for a key that types none.
    pub unmodified: u32,
}

/// On a surface that takes text, text an input method committed, which no
/// single key typed. It lives until the callback returns.
#[repr(C)]
pub struct MimiEventDataSurfaceText {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
}

/// On a surface that takes text, an input method's composition in
/// progress, for the app to draw at its caret: the platform can't show it
/// on a surface that's the app's to draw. Empty when the composition ends.
/// `cursor` is where its own caret is, in bytes into `text`; -1: none.
#[repr(C)]
pub struct MimiEventDataSurfacePreedit {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub text: *const c_char,
    pub cursor: i32,
}

/// On a surface that takes text, an input method takes back text around
/// the app's caret, `before` and `after` it, in characters, which the app
/// deletes before what comes next.
#[repr(C)]
pub struct MimiEventDataSurfaceDeleteSurrounding {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub before: u32,
    pub after: u32,
}

/// The pointer moved over the surface (anywhere, while a button is held),
/// in points from its top left. Not sent while the pointer is locked.
#[repr(C)]
pub struct MimiEventDataSurfacePointerMoved {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub position: MimiOffset2Df,
    pub modifiers: MimiKeyModifierFlags,
}

/// The pointer left the surface.
#[repr(C)]
pub struct MimiEventDataSurfacePointerLeft {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

/// A pointer button went down or up at `position`, in points from the
/// surface's top left.
#[repr(C)]
pub struct MimiEventDataSurfaceButton {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub button: MimiMouseButton,
    /// For `MIMI_MOUSE_BUTTON_OTHER`, the platform's number for it.
    pub otherButton: u32,
    pub pressed: MimiBool32,
    pub position: MimiOffset2Df,
    pub modifiers: MimiKeyModifierFlags,
}

/// The wheel turned, or a trackpad scrolled. Positive: towards the end
/// (down, right), with the user's scrolling direction applied.
#[repr(C)]
pub struct MimiEventDataSurfaceScroll {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub unit: MimiScrollUnit,
    pub delta: MimiOffset2Df,
    pub modifiers: MimiKeyModifierFlags,
}

/// While the pointer is locked: how far it moved, in points, accelerated
/// as the cursor would be.
#[repr(C)]
pub struct MimiEventDataSurfaceMotion {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub delta: MimiOffset2Df,
}

/// While the pointer is locked: how far the mouse moved, in the device's
/// own counts, before the host's acceleration, sent with `SURFACE_MOTION`
/// for an app that applies its own (a game's camera).
#[repr(C)]
pub struct MimiEventDataSurfaceRawMotion {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
    pub delta: MimiOffset2Df,
}

/// The platform ended the surface's pointer lock (the user pressed its key
/// for it, another app took the pointer): `MIMI_BOOL_PROPERTY_POINTER_LOCK`
/// is false now.
#[repr(C)]
pub struct MimiEventDataPointerLockEnded {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

/// The platform ended the surface's keyboard grab (it lost focus):
/// `MIMI_BOOL_PROPERTY_KEYBOARD_GRAB` is false now.
#[repr(C)]
pub struct MimiEventDataKeyboardGrabEnded {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub node: MimiNode,
    /// The node's `userData`: what it was made with, or what
    /// `mimiSetNodeUserData` set since.
    pub nodeUserData: *mut c_void,
}

fn key_code(code: KeyCode) -> MimiKeyCode {
    match code {
        KeyCode::KeyA => MIMI_KEY_CODE_KEY_A,
        KeyCode::KeyB => MIMI_KEY_CODE_KEY_B,
        KeyCode::KeyC => MIMI_KEY_CODE_KEY_C,
        KeyCode::KeyD => MIMI_KEY_CODE_KEY_D,
        KeyCode::KeyE => MIMI_KEY_CODE_KEY_E,
        KeyCode::KeyF => MIMI_KEY_CODE_KEY_F,
        KeyCode::KeyG => MIMI_KEY_CODE_KEY_G,
        KeyCode::KeyH => MIMI_KEY_CODE_KEY_H,
        KeyCode::KeyI => MIMI_KEY_CODE_KEY_I,
        KeyCode::KeyJ => MIMI_KEY_CODE_KEY_J,
        KeyCode::KeyK => MIMI_KEY_CODE_KEY_K,
        KeyCode::KeyL => MIMI_KEY_CODE_KEY_L,
        KeyCode::KeyM => MIMI_KEY_CODE_KEY_M,
        KeyCode::KeyN => MIMI_KEY_CODE_KEY_N,
        KeyCode::KeyO => MIMI_KEY_CODE_KEY_O,
        KeyCode::KeyP => MIMI_KEY_CODE_KEY_P,
        KeyCode::KeyQ => MIMI_KEY_CODE_KEY_Q,
        KeyCode::KeyR => MIMI_KEY_CODE_KEY_R,
        KeyCode::KeyS => MIMI_KEY_CODE_KEY_S,
        KeyCode::KeyT => MIMI_KEY_CODE_KEY_T,
        KeyCode::KeyU => MIMI_KEY_CODE_KEY_U,
        KeyCode::KeyV => MIMI_KEY_CODE_KEY_V,
        KeyCode::KeyW => MIMI_KEY_CODE_KEY_W,
        KeyCode::KeyX => MIMI_KEY_CODE_KEY_X,
        KeyCode::KeyY => MIMI_KEY_CODE_KEY_Y,
        KeyCode::KeyZ => MIMI_KEY_CODE_KEY_Z,
        KeyCode::Digit0 => MIMI_KEY_CODE_DIGIT_0,
        KeyCode::Digit1 => MIMI_KEY_CODE_DIGIT_1,
        KeyCode::Digit2 => MIMI_KEY_CODE_DIGIT_2,
        KeyCode::Digit3 => MIMI_KEY_CODE_DIGIT_3,
        KeyCode::Digit4 => MIMI_KEY_CODE_DIGIT_4,
        KeyCode::Digit5 => MIMI_KEY_CODE_DIGIT_5,
        KeyCode::Digit6 => MIMI_KEY_CODE_DIGIT_6,
        KeyCode::Digit7 => MIMI_KEY_CODE_DIGIT_7,
        KeyCode::Digit8 => MIMI_KEY_CODE_DIGIT_8,
        KeyCode::Digit9 => MIMI_KEY_CODE_DIGIT_9,
        KeyCode::Backquote => MIMI_KEY_CODE_BACKQUOTE,
        KeyCode::Minus => MIMI_KEY_CODE_MINUS,
        KeyCode::Equal => MIMI_KEY_CODE_EQUAL,
        KeyCode::BracketLeft => MIMI_KEY_CODE_BRACKET_LEFT,
        KeyCode::BracketRight => MIMI_KEY_CODE_BRACKET_RIGHT,
        KeyCode::Backslash => MIMI_KEY_CODE_BACKSLASH,
        KeyCode::Semicolon => MIMI_KEY_CODE_SEMICOLON,
        KeyCode::Quote => MIMI_KEY_CODE_QUOTE,
        KeyCode::Comma => MIMI_KEY_CODE_COMMA,
        KeyCode::Period => MIMI_KEY_CODE_PERIOD,
        KeyCode::Slash => MIMI_KEY_CODE_SLASH,
        KeyCode::IntlBackslash => MIMI_KEY_CODE_INTL_BACKSLASH,
        KeyCode::IntlRo => MIMI_KEY_CODE_INTL_RO,
        KeyCode::IntlYen => MIMI_KEY_CODE_INTL_YEN,
        KeyCode::Escape => MIMI_KEY_CODE_ESCAPE,
        KeyCode::Tab => MIMI_KEY_CODE_TAB,
        KeyCode::CapsLock => MIMI_KEY_CODE_CAPS_LOCK,
        KeyCode::Backspace => MIMI_KEY_CODE_BACKSPACE,
        KeyCode::Enter => MIMI_KEY_CODE_ENTER,
        KeyCode::Space => MIMI_KEY_CODE_SPACE,
        KeyCode::ShiftLeft => MIMI_KEY_CODE_SHIFT_LEFT,
        KeyCode::ShiftRight => MIMI_KEY_CODE_SHIFT_RIGHT,
        KeyCode::ControlLeft => MIMI_KEY_CODE_CONTROL_LEFT,
        KeyCode::ControlRight => MIMI_KEY_CODE_CONTROL_RIGHT,
        KeyCode::AltLeft => MIMI_KEY_CODE_ALT_LEFT,
        KeyCode::AltRight => MIMI_KEY_CODE_ALT_RIGHT,
        KeyCode::MetaLeft => MIMI_KEY_CODE_META_LEFT,
        KeyCode::MetaRight => MIMI_KEY_CODE_META_RIGHT,
        KeyCode::ContextMenu => MIMI_KEY_CODE_CONTEXT_MENU,
        KeyCode::Insert => MIMI_KEY_CODE_INSERT,
        KeyCode::Delete => MIMI_KEY_CODE_DELETE,
        KeyCode::Home => MIMI_KEY_CODE_HOME,
        KeyCode::End => MIMI_KEY_CODE_END,
        KeyCode::PageUp => MIMI_KEY_CODE_PAGE_UP,
        KeyCode::PageDown => MIMI_KEY_CODE_PAGE_DOWN,
        KeyCode::ArrowUp => MIMI_KEY_CODE_ARROW_UP,
        KeyCode::ArrowDown => MIMI_KEY_CODE_ARROW_DOWN,
        KeyCode::ArrowLeft => MIMI_KEY_CODE_ARROW_LEFT,
        KeyCode::ArrowRight => MIMI_KEY_CODE_ARROW_RIGHT,
        KeyCode::PrintScreen => MIMI_KEY_CODE_PRINT_SCREEN,
        KeyCode::ScrollLock => MIMI_KEY_CODE_SCROLL_LOCK,
        KeyCode::Pause => MIMI_KEY_CODE_PAUSE,
        KeyCode::NumLock => MIMI_KEY_CODE_NUM_LOCK,
        KeyCode::Numpad0 => MIMI_KEY_CODE_NUMPAD_0,
        KeyCode::Numpad1 => MIMI_KEY_CODE_NUMPAD_1,
        KeyCode::Numpad2 => MIMI_KEY_CODE_NUMPAD_2,
        KeyCode::Numpad3 => MIMI_KEY_CODE_NUMPAD_3,
        KeyCode::Numpad4 => MIMI_KEY_CODE_NUMPAD_4,
        KeyCode::Numpad5 => MIMI_KEY_CODE_NUMPAD_5,
        KeyCode::Numpad6 => MIMI_KEY_CODE_NUMPAD_6,
        KeyCode::Numpad7 => MIMI_KEY_CODE_NUMPAD_7,
        KeyCode::Numpad8 => MIMI_KEY_CODE_NUMPAD_8,
        KeyCode::Numpad9 => MIMI_KEY_CODE_NUMPAD_9,
        KeyCode::NumpadDivide => MIMI_KEY_CODE_NUMPAD_DIVIDE,
        KeyCode::NumpadMultiply => MIMI_KEY_CODE_NUMPAD_MULTIPLY,
        KeyCode::NumpadSubtract => MIMI_KEY_CODE_NUMPAD_SUBTRACT,
        KeyCode::NumpadAdd => MIMI_KEY_CODE_NUMPAD_ADD,
        KeyCode::NumpadEnter => MIMI_KEY_CODE_NUMPAD_ENTER,
        KeyCode::NumpadDecimal => MIMI_KEY_CODE_NUMPAD_DECIMAL,
        KeyCode::NumpadEqual => MIMI_KEY_CODE_NUMPAD_EQUAL,
        KeyCode::NumpadComma => MIMI_KEY_CODE_NUMPAD_COMMA,
        KeyCode::KanaMode => MIMI_KEY_CODE_KANA_MODE,
        KeyCode::Lang1 => MIMI_KEY_CODE_LANG_1,
        KeyCode::Lang2 => MIMI_KEY_CODE_LANG_2,
        KeyCode::Convert => MIMI_KEY_CODE_CONVERT,
        KeyCode::NonConvert => MIMI_KEY_CODE_NON_CONVERT,
        KeyCode::F1 => MIMI_KEY_CODE_F1,
        KeyCode::F2 => MIMI_KEY_CODE_F2,
        KeyCode::F3 => MIMI_KEY_CODE_F3,
        KeyCode::F4 => MIMI_KEY_CODE_F4,
        KeyCode::F5 => MIMI_KEY_CODE_F5,
        KeyCode::F6 => MIMI_KEY_CODE_F6,
        KeyCode::F7 => MIMI_KEY_CODE_F7,
        KeyCode::F8 => MIMI_KEY_CODE_F8,
        KeyCode::F9 => MIMI_KEY_CODE_F9,
        KeyCode::F10 => MIMI_KEY_CODE_F10,
        KeyCode::F11 => MIMI_KEY_CODE_F11,
        KeyCode::F12 => MIMI_KEY_CODE_F12,
        KeyCode::F13 => MIMI_KEY_CODE_F13,
        KeyCode::F14 => MIMI_KEY_CODE_F14,
        KeyCode::F15 => MIMI_KEY_CODE_F15,
        KeyCode::F16 => MIMI_KEY_CODE_F16,
        KeyCode::F17 => MIMI_KEY_CODE_F17,
        KeyCode::F18 => MIMI_KEY_CODE_F18,
        KeyCode::F19 => MIMI_KEY_CODE_F19,
        KeyCode::F20 => MIMI_KEY_CODE_F20,
        KeyCode::F21 => MIMI_KEY_CODE_F21,
        KeyCode::F22 => MIMI_KEY_CODE_F22,
        KeyCode::F23 => MIMI_KEY_CODE_F23,
        KeyCode::F24 => MIMI_KEY_CODE_F24,
        _ => MIMI_KEY_CODE_UNIDENTIFIED,
    }
}

fn modifiers(m: &Modifiers) -> MimiKeyModifierFlags {
    let mut flags = 0;
    for (on, bit) in [
        (m.shift, MIMI_KEY_MODIFIER_SHIFT_BIT),
        (m.control, MIMI_KEY_MODIFIER_CONTROL_BIT),
        (m.alt, MIMI_KEY_MODIFIER_ALT_BIT),
        (m.meta, MIMI_KEY_MODIFIER_META_BIT),
    ] {
        if on {
            flags |= bit;
        }
    }
    flags
}

fn offset(p: Point) -> MimiOffset2Df {
    MimiOffset2Df { x: p.x, y: p.y }
}

/// The surfaces that are ready, by node, for any thread to acquire.
static READY: Mutex<Option<HashMap<u64, SurfaceHandle>>> = Mutex::new(None);
/// The surfaces the app holds, by handle.
static ACQUIRED: Mutex<Option<HashMap<u64, SurfaceHandle>>> = Mutex::new(None);

fn lock<T>(m: &'static Mutex<Option<T>>) -> Result<std::sync::MutexGuard<'static, Option<T>>> {
    m.lock().map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "poisoned"))
}

/// A node's surface is ready: any thread may acquire it.
pub(crate) fn ready(id: u64, surface: &SurfaceHandle) {
    if let Ok(mut ready) = lock(&READY) {
        ready.get_or_insert_with(HashMap::new).insert(id, surface.clone());
    }
}

/// A node's gone: its surface can't be acquired any more (what's acquired
/// stays).
pub(crate) fn forget(id: u64) {
    if let Ok(mut ready) = lock(&READY)
        && let Some(ready) = ready.as_mut()
    {
        ready.remove(&id);
    }
}

/// The instance is gone: no surface can be acquired any more. Those
/// acquired stay until released, as after their node is gone: a render
/// thread may still be drawing on one.
pub(crate) fn forget_all() {
    if let Ok(mut ready) = lock(&READY) {
        *ready = None;
    }
}

/// Sends a surface's events: the ones `deliver` passes on.
pub(crate) fn deliver(id: NodeId, event: &UiEvent) {
    let node: MimiNode = id.into();
    let nodeUserData = user_data(id);
    let next = std::ptr::null();
    macro_rules! send {
        ($name:ident, $tag:ident $(, $field:ident: $value:expr)*) => {
            events::emit(&$name { r#type: $tag, next, node, nodeUserData $(, $field: $value)* })
        };
    }
    match event {
        UiEvent::SurfaceReady(surface) => {
            ready(id.raw(), surface);
            send!(MimiEventDataSurfaceReady, MIMI_TYPE_EVENT_DATA_SURFACE_READY, size: surface.size().into())
        }
        UiEvent::SurfaceResized(size) => {
            send!(MimiEventDataSurfaceResized, MIMI_TYPE_EVENT_DATA_SURFACE_RESIZED, size: (*size).into())
        }
        UiEvent::PointerLockEnded => send!(MimiEventDataPointerLockEnded, MIMI_TYPE_EVENT_DATA_POINTER_LOCK_ENDED),
        UiEvent::KeyboardGrabEnded => send!(MimiEventDataKeyboardGrabEnded, MIMI_TYPE_EVENT_DATA_KEYBOARD_GRAB_ENDED),
        UiEvent::SurfaceInput(input) => match input {
            SurfaceInput::Key { code, native, pressed, repeat, modifiers: m, text, unmodified } => {
                let text = text.as_deref().map(c_string);
                send!(
                    MimiEventDataSurfaceKey,
                    MIMI_TYPE_EVENT_DATA_SURFACE_KEY,
                    keyCode: key_code(*code),
                    nativeCode: *native,
                    pressed: events::flag(*pressed),
                    repeat: events::flag(*repeat),
                    modifiers: modifiers(m),
                    text: text.as_ref().map_or(std::ptr::null(), |t| t.as_ptr()),
                    unmodified: unmodified.map_or(0, u32::from)
                )
            }
            SurfaceInput::Text(text) => {
                let text = c_string(text);
                send!(MimiEventDataSurfaceText, MIMI_TYPE_EVENT_DATA_SURFACE_TEXT, text: text.as_ptr())
            }
            SurfaceInput::Preedit { text, cursor } => {
                let at = cursor.and_then(|c| i32::try_from(c).ok()).unwrap_or(-1);
                let text = c_string(text);
                send!(MimiEventDataSurfacePreedit, MIMI_TYPE_EVENT_DATA_SURFACE_PREEDIT, text: text.as_ptr(), cursor: at)
            }
            SurfaceInput::DeleteSurrounding { before, after } => send!(
                MimiEventDataSurfaceDeleteSurrounding,
                MIMI_TYPE_EVENT_DATA_SURFACE_DELETE_SURROUNDING,
                before: u32::try_from(*before).unwrap_or(u32::MAX),
                after: u32::try_from(*after).unwrap_or(u32::MAX)
            ),
            SurfaceInput::PointerMoved { position, modifiers: m } => send!(
                MimiEventDataSurfacePointerMoved,
                MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_MOVED,
                position: offset(*position),
                modifiers: modifiers(m)
            ),
            SurfaceInput::PointerLeft => {
                send!(MimiEventDataSurfacePointerLeft, MIMI_TYPE_EVENT_DATA_SURFACE_POINTER_LEFT)
            }
            SurfaceInput::Button { button, pressed, position, modifiers: m } => {
                let (button, otherButton) = match button {
                    MouseButton::Primary => (MIMI_MOUSE_BUTTON_PRIMARY, 0),
                    MouseButton::Secondary => (MIMI_MOUSE_BUTTON_SECONDARY, 0),
                    MouseButton::Middle => (MIMI_MOUSE_BUTTON_MIDDLE, 0),
                    MouseButton::Back => (MIMI_MOUSE_BUTTON_BACK, 0),
                    MouseButton::Forward => (MIMI_MOUSE_BUTTON_FORWARD, 0),
                    MouseButton::Other(n) => (MIMI_MOUSE_BUTTON_OTHER, u32::from(*n)),
                    _ => (MIMI_MOUSE_BUTTON_OTHER, 0),
                };
                send!(
                    MimiEventDataSurfaceButton,
                    MIMI_TYPE_EVENT_DATA_SURFACE_BUTTON,
                    button: button,
                    otherButton: otherButton,
                    pressed: events::flag(*pressed),
                    position: offset(*position),
                    modifiers: modifiers(m)
                )
            }
            SurfaceInput::Scroll { delta, modifiers: m } => {
                let (unit, delta) = match delta {
                    ScrollDelta::Lines { x, y } => (MIMI_SCROLL_UNIT_LINES, MimiOffset2Df { x: *x, y: *y }),
                    ScrollDelta::Points { x, y } => (MIMI_SCROLL_UNIT_POINTS, MimiOffset2Df { x: *x, y: *y }),
                };
                send!(
                    MimiEventDataSurfaceScroll,
                    MIMI_TYPE_EVENT_DATA_SURFACE_SCROLL,
                    unit: unit,
                    delta: delta,
                    modifiers: modifiers(m)
                )
            }
            SurfaceInput::Motion { dx, dy } => send!(
                MimiEventDataSurfaceMotion,
                MIMI_TYPE_EVENT_DATA_SURFACE_MOTION,
                delta: MimiOffset2Df { x: *dx, y: *dy }
            ),
            SurfaceInput::RawMotion { dx, dy } => send!(
                MimiEventDataSurfaceRawMotion,
                MIMI_TYPE_EVENT_DATA_SURFACE_RAW_MOTION,
                delta: MimiOffset2Df { x: *dx, y: *dy }
            ),
            _ => {}
        },
        _ => {}
    }
}

/// Acquires a GPU surface's native surface, once it's ready
/// (`SURFACE_READY`), for the app's render thread: it keeps the native
/// surface alive until `mimiReleaseSurface`, after the node or the
/// instance is gone too.
/// Any thread may call it.
///
/// # Safety
/// `surface` is valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID CALL_ORDER_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiAcquireSurface(node: MimiNode, surface: *mut MimiSurface) -> MimiResult {
    api("mimiAcquireSurface", &[("node", node.0)], || {
        let out = unsafe { out_ref(surface, "surface")? };
        if node.0 == 0 {
            return Err(Error::new(MIMI_ERROR_HANDLE_INVALID, "node-null", "a node is MIMI_NULL_HANDLE"));
        }
        let handle = lock(&READY)?.as_ref().and_then(|r| r.get(&node.0).cloned()).ok_or_else(|| {
            Error::new(
                MIMI_ERROR_CALL_ORDER_INVALID,
                "not-ready",
                format!(
                    "node {} has no surface: it isn't a GPU surface, it isn't ready (SURFACE_READY), or it's gone",
                    node.0
                ),
            )
        })?;
        let id = next_handle();
        lock(&ACQUIRED)?.get_or_insert_with(HashMap::new).insert(id, handle);
        *out = MimiSurface(id);
        Ok(())
    })
}

/// Releases a surface `mimiAcquireSurface` gave, once what the app made on
/// it is gone: the native surface goes with its last holder. Any thread
/// may call it. `MIMI_NULL_HANDLE` does nothing.
///
/// @thread any
/// @errors HANDLE_INVALID RUNTIME_FAILURE
/// @param surface optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiReleaseSurface(surface: MimiSurface) -> MimiResult {
    if surface.0 == 0 {
        return MIMI_SUCCESS;
    }
    api("mimiReleaseSurface", &[("surface", surface.0)], || {
        let gone = lock(&ACQUIRED)?.as_mut().and_then(|a| a.remove(&surface.0));
        gone.map(drop).ok_or_else(|| {
            Error::new(MIMI_ERROR_HANDLE_INVALID, "surface", format!("surface {} isn't acquired", surface.0))
        })
    })
}

/// A surface's size now, kept current as the platform lays it out, for a
/// render thread to read before each frame. Any thread may call it.
///
/// # Safety
/// `size` is valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetSurfaceSize(surface: MimiSurface, size: *mut MimiSurfaceSize) -> MimiResult {
    api("mimiGetSurfaceSize", &[("surface", surface.0)], || {
        let out = unsafe { out_ref(size, "size")? };
        let handle = acquired(surface)?;
        *out = handle.size().into();
        Ok(())
    })
}

/// Which platform an acquired surface's native surface is, so the app
/// asks that platform's extension for its handles rather than trying
/// each, every refusal an error to the messenger. Any thread may call it.
///
/// # Safety
/// `platform` is valid for a write.
///
/// @thread any
/// @errors VALIDATION_FAILURE HANDLE_INVALID RUNTIME_FAILURE
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetSurfacePlatform(
    surface: MimiSurface,
    platform: *mut MimiSurfacePlatform,
) -> MimiResult {
    api("mimiGetSurfacePlatform", &[("surface", surface.0)], || {
        use mitsuami::raw_window_handle::{HasWindowHandle, RawWindowHandle};
        let out = unsafe { out_ref(platform, "platform")? };
        let handle = acquired(surface)?;
        *out = match handle.window_handle().map(|w| w.as_raw()) {
            Ok(RawWindowHandle::Wayland(_)) => MIMI_SURFACE_PLATFORM_WAYLAND,
            Ok(RawWindowHandle::Xcb(_)) => MIMI_SURFACE_PLATFORM_XCB,
            Ok(RawWindowHandle::Xlib(_)) => MIMI_SURFACE_PLATFORM_XLIB,
            Ok(RawWindowHandle::AppKit(_)) => MIMI_SURFACE_PLATFORM_APPKIT,
            Ok(RawWindowHandle::Win32(_)) => MIMI_SURFACE_PLATFORM_WIN32,
            _ => MIMI_SURFACE_PLATFORM_UNKNOWN,
        };
        Ok(())
    })
}

/// Writes a key code's W3C name (`"KeyW"`, `"ArrowLeft"`) into `buffer`,
/// which holds `MIMI_MAX_KEY_CODE_STRING_SIZE` bytes, as `KeyCode::name`
/// gives it in Rust: one this library doesn't know is `"Unidentified"`.
/// Any thread may call it.
///
/// # Safety
/// `buffer` is null or holds `MIMI_MAX_KEY_CODE_STRING_SIZE` bytes.
///
/// @thread any
/// @errors VALIDATION_FAILURE
/// @param buffer array=MIMI_MAX_KEY_CODE_STRING_SIZE
/// @global
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiKeyCodeToString(code: MimiKeyCode, buffer: *mut c_char) -> MimiResult {
    if buffer.is_null() {
        return MIMI_ERROR_VALIDATION_FAILURE;
    }
    let name = KeyCode::ALL.iter().find(|k| key_code(**k) == code).map_or("Unidentified", |k| k.name());
    let bytes = name.as_bytes();
    let len = bytes.len().min(MIMI_MAX_KEY_CODE_STRING_SIZE - 1);
    unsafe {
        std::ptr::copy_nonoverlapping(bytes.as_ptr(), buffer.cast(), len);
        *buffer.add(len) = 0;
    }
    MIMI_SUCCESS
}

/// The native surface an acquired handle holds: for the platforms' surface
/// extensions.
pub(crate) fn acquired(surface: MimiSurface) -> Result<SurfaceHandle> {
    lock(&ACQUIRED)?.as_ref().and_then(|a| a.get(&surface.0).cloned()).ok_or_else(|| {
        Error::new(MIMI_ERROR_HANDLE_INVALID, "surface", format!("surface {} isn't acquired", surface.0))
    })
}

/// Shows an image of the app's as the cursor over a GPU surface, at its
/// scale; `hotspot` is the point that points, in points from its top left.
/// One of the platform's own is `MIMI_ENUM_PROPERTY_CURSOR`'s.
///
/// # Safety
/// `pixels` points to a valid `MimiImagePixels`.
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetCursorImage(
    node: MimiNode,
    pixels: *const MimiImagePixels,
    hotspot: MimiOffset2Df,
) -> MimiResult {
    api("mimiSetCursorImage", &[("node", node.0)], || {
        kinds::node("mimiSetCursorImage", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let image = unsafe { images::pixels_of(pixels, "pixels")? };
        finite("hotspot", &[f64::from(hotspot.x), f64::from(hotspot.y)])?;
        let hotspot = Point::new(hotspot.x, hotspot.y);
        crate::set_prop(&ui, id, Prop::Cursor(Cursor::Image { pixels: image, hotspot }))
    })
}

/// Where a GPU surface that takes text has its caret, in points from its
/// top left, so the platform opens an input method's candidates by it;
/// NULL: nowhere.
///
/// # Safety
/// `rect` is null or points to a rectangle.
///
/// @errors node
/// @param rect optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetTextCursor(node: MimiNode, rect: *const MimiRect2Df) -> MimiResult {
    api("mimiSetTextCursor", &[("node", node.0)], || {
        kinds::node("mimiSetTextCursor", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let caret = match unsafe { rect.as_ref() } {
            None => None,
            Some(r) => {
                finite("rect", &[r.offset.x, r.offset.y, r.extent.width, r.extent.height].map(f64::from))?;
                Some(Rect::new(r.offset.x, r.offset.y, r.extent.width, r.extent.height))
            }
        };
        crate::set_prop(&ui, id, Prop::TextCursor(caret))
    })
}
