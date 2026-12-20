//! Raw Win32 settings for built-in widgets, past their semantic props.

use std::rc::Rc;

use mitsuami_core::reactive::{IntoValue, Value};
use mitsuami_core::{List, Opaque, Table, Tweak};
use mitsuami_widgets::{
    Button, Checkbox, Group, Icon, Image, MenuButton, NumberInput, PasswordInput, Progress, ScrollView, Select,
    Separator, Sidebar, Slider, Spinner, Switch, Text, TextArea, TextInput,
};

use crate::bindings as w;

/// A built-in widget's native control: its window, and what's commonly
/// asked of one. Every widget's is a plain `HWND` of the class
/// [`Tweakable`] names in its docs; send it the messages that class takes.
#[derive(Clone, Copy, Debug)]
pub struct Control(w::HWND);

impl Control {
    pub fn hwnd(&self) -> w::HWND {
        self.0
    }

    /// `SendMessageW` to the control.
    pub fn send(&self, message: u32, wparam: usize, lparam: isize) -> isize {
        unsafe { w::SendMessageW(self.0, message, wparam, lparam) }
    }

    pub fn style(&self) -> u32 {
        unsafe { w::GetWindowLongPtrW(self.0, w::GWL_STYLE) as u32 }
    }

    pub fn is_enabled(&self) -> bool {
        unsafe { w::IsWindowEnabled(self.0).as_bool() }
    }

    /// Its window text: a label's or button's caption, a field's text.
    pub fn text(&self) -> String {
        crate::backend::window_text(self.0)
    }
}

/// A built-in widget that has a native control to tweak. Its control's
/// class: `Text` a `STATIC`; `Button`, `Checkbox` and `Switch` a `BUTTON`;
/// `MenuButton` a `BUTTON` with `BS_SPLITBUTTON`; `TextInput` and
/// `TextArea` an `EDIT`; `PasswordInput` an `EDIT` with `ES_PASSWORD`; `NumberInput` an `EDIT` (its up-down control is
/// a sibling); `Select` a `COMBOBOX`; `Slider` a `msctls_trackbar32`;
/// `Progress` and `Spinner` a `msctls_progress32`; `Group` a `BUTTON` with
/// `BS_GROUPBOX` behind its content; `Image`, `Icon` and `Separator` a
/// `STATIC`; `ScrollView` our host, which has the scroll bars; `Sidebar`
/// a `SysListView32`; `List` and `Table` a `SysListView32` in report view.
pub trait Tweakable {}

impl Tweakable for Text {}
impl Tweakable for Button {}
impl Tweakable for MenuButton {}
impl Tweakable for Checkbox {}
impl Tweakable for Switch {}
impl Tweakable for TextInput {}
impl Tweakable for PasswordInput {}
impl Tweakable for TextArea {}
impl Tweakable for NumberInput {}
impl Tweakable for Select {}
impl Tweakable for Slider {}
impl Tweakable for Progress {}
impl Tweakable for Spinner {}
impl Tweakable for Group {}
impl Tweakable for Image {}
impl Tweakable for Icon {}
impl Tweakable for Separator {}
impl Tweakable for ScrollView {}
impl<T> Tweakable for Sidebar<T> {}
impl Tweakable for List {}
impl Tweakable for Table {}

/// Settings as the backend runs them, on the node's window.
pub(crate) type TweakFn = Rc<dyn Fn(w::HWND)>;

/// Raw settings for a built-in widget's control:
/// `win32::tweak(|b: &Control| { b.send(BCM_SETSHIELD, 0, 1); })`. See
/// [`Tweak`].
pub fn tweak<W: Tweakable>(apply: impl Fn(&Control) + 'static) -> Tweak<W> {
    tweak_with(Value::Static(()), move |native, ()| apply(native))
}

/// A tweak for any node with a window, as a node's `Prop::Tweak`: for
/// bindings, where the widget's type isn't known (the C API's
/// `mimiSetWin32TweakROP`).
pub fn tweak_any(apply: impl Fn(&Control) + 'static) -> Opaque {
    let run: TweakFn = Rc::new(move |hwnd| apply(&Control(hwnd)));
    Opaque::new("win32 tweak", run)
}

/// Raw settings made from a value, applied again whenever it changes.
pub fn tweak_with<W: Tweakable, T: Clone + 'static>(
    value: impl IntoValue<T>,
    apply: impl Fn(&Control, &T) + 'static,
) -> Tweak<W> {
    let apply = Rc::new(apply);
    Tweak::new(value.into_value(), move |value| {
        let apply = apply.clone();
        let run: TweakFn = Rc::new(move |hwnd| apply(&Control(hwnd), &value));
        Opaque::new("win32 tweak", run)
    })
}
