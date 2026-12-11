//! Raw Qt Quick settings for built-in widgets, past their semantic props.

use std::rc::Rc;

use mitsuami_core::reactive::{IntoValue, Value};
use mitsuami_core::{List, Opaque, Table, Tweak};
use mitsuami_widgets::Sidebar;
use mitsuami_widgets::{
    Button, Checkbox, ColorWell, FileIcon, Group, Icon, Image, MenuButton, NumberInput, PasswordInput, Progress,
    RadioGroup, ScrollView, SearchInput, Select, Separator, Slider, Spinner, Split, SplitButton, Switch, Text,
    TextArea, TextInput, ToggleButton,
};

use crate::ffi::QmlObject;

/// A built-in widget, and what shows it: every widget is a QML item,
/// reached through a [`QmlObject`].
pub trait Tweakable {}

/// A `QQC2.Button`.
impl Tweakable for Button {}

/// A checkable `QQC2.Button`.
impl Tweakable for ToggleButton {}

/// A `QQC2.Button` that opens a `QQC2.Menu` (its `mitsuamiButtonMenu`).
impl Tweakable for MenuButton {}

/// The action's `QQC2.Button`, with the arrow `QQC2.Button` inside it.
impl Tweakable for SplitButton {}

/// A `QQC2.GroupBox`, drawn behind the group's content.
impl Tweakable for Group {}

/// A `QQC2.SplitView`.
impl Tweakable for Split {}

/// A `QQC2.CheckBox`.
impl Tweakable for Checkbox {}

/// A `QQC2.Switch`.
impl Tweakable for Switch {}

/// A `QQC2.ComboBox`.
impl Tweakable for Select {}

/// The `ColumnLayout` its `QQC2.RadioButton`s are in.
impl Tweakable for RadioGroup {}

/// A `QQC2.Slider`.
impl Tweakable for Slider {}

/// A `QQC2.SpinBox`.
impl Tweakable for NumberInput {}

/// A `QQC2.Button` showing the colour, with its `ColorDialog` inside.
impl Tweakable for ColorWell {}

/// A `QQC2.ProgressBar`.
impl Tweakable for Progress {}

/// A `QQC2.BusyIndicator`.
impl Tweakable for Spinner {}

/// A `Kirigami.Separator`.
impl Tweakable for Separator {}

/// A QtQuick `Image`.
impl Tweakable for Image {}

/// A `Kirigami.Icon`.
impl Tweakable for Icon {}

/// A `Kirigami.Icon`.
impl Tweakable for FileIcon {}

/// A `QQC2.TextField`.
impl Tweakable for TextInput {}

/// The `QQC2.TextArea`, not the `QQC2.ScrollView` around it (its
/// `parent`'s parent).
impl Tweakable for TextArea {}

/// A `Kirigami.PasswordField`, a `QQC2.TextField`.
impl Tweakable for PasswordInput {}

/// A `Kirigami.SearchField`, a `QQC2.TextField`.
impl Tweakable for SearchInput {}

/// A `QQC2.ScrollView`, whose `contentItem` is the `Flickable` that
/// scrolls.
impl Tweakable for ScrollView {}

/// A QML `ListView`, in a `QQC2.ScrollView` (its parent's parent).
impl Tweakable for List {}

/// A QML `TableView`, in a `QQC2.ScrollView` under a
/// `QQC2.HorizontalHeaderView` (in their parent's parent).
impl Tweakable for Table {}

/// A `QQC2.Label`.
impl Tweakable for Text {}

/// The `Kirigami.ScrollablePage` in the window's page row, whose column
/// is as wide as `Kirigami.ColumnView.preferredWidth` asks, or the row's
/// default column. Its QML `ListView` is its `mitsuamiSidebarList` child.
impl<T> Tweakable for Sidebar<T> {}

/// Settings as the backend runs them, on the node's item.
pub(crate) type TweakFn = Rc<dyn Fn(QmlObject)>;

/// Raw settings for a built-in widget's QML item, by property name:
/// `kirigami::tweak(|b: &QmlObject| b.set_bool("checkable", true))`. See
/// [`Tweak`].
pub fn tweak<W: Tweakable>(apply: impl Fn(&QmlObject) + 'static) -> Tweak<W> {
    tweak_with(Value::Static(()), move |item, ()| apply(item))
}

/// Raw settings made from a value, applied again whenever it changes:
/// `kirigami::tweak_with(on, |b: &QmlObject, on| b.set_bool("checked", *on))`.
pub fn tweak_with<W: Tweakable, T: Clone + 'static>(
    value: impl IntoValue<T>,
    apply: impl Fn(&QmlObject, &T) + 'static,
) -> Tweak<W> {
    let apply = Rc::new(apply);
    Tweak::new(value.into_value(), move |value| {
        let apply = apply.clone();
        let run: TweakFn = Rc::new(move |item: QmlObject| apply(&item, &value));
        Opaque::new("qml tweak", run)
    })
}

/// For bindings in other languages, which make nodes by kind: settings for
/// a node of any kind, run on its item as [`tweak`]'s are. Set it with
/// `Prop::Tweak`.
pub fn tweak_any(apply: impl Fn(QmlObject) + 'static) -> Opaque {
    let run: TweakFn = Rc::new(apply);
    Opaque::new("qml tweak", run)
}
