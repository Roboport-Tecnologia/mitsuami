//! `MIMI_ROP_winui_native`: on Windows, a node's own `UIElement` to
//! tweak, and XAML elements the app makes, as nodes.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiFlags64, MimiInstance, MimiNode, MimiResult, MimiStructureType};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_winui_native",
    version: 1,
    number: 4,
    requires: &[],
    functions: &[
        mitsuami_ffi::function!(mimiSetWinUiTweakROP),
        mitsuami_ffi::function!(mimiCreateWinUiViewROP),
        mitsuami_ffi::function!(mimiSetMenuBarPlaceROP),
        mitsuami_ffi::function!(mimiSetToolbarPlaceROP),
        mitsuami_ffi::function!(mimiSetWindowPlacementROP),
        mitsuami_ffi::function!(mimiSetFullScreenMenuBarROP),
        mitsuami_ffi::function!(mimiSetWinUiPropertyROP),
        mitsuami_ffi::function!(mimiMergeWinUiResourcesROP),
    ],
    kinds: &[],
};

pub const MIMI_TYPE_WIN_UI_VIEW_CREATE_INFO_ROP: MimiStructureType = 1000003001;

/// Where the app's windows put the menu bar `mimiSetMenuBar` gives them,
/// as `mitsuami::winui::MenuBarPlace`. Its values are in the extension's
/// thousand, as all its values are.
pub type MimiMenuBarPlaceROP = i32;
/// A bar under the title bar, Windows' default.
pub const MIMI_MENU_BAR_PLACE_BELOW_TITLE_BAR_ROP: MimiMenuBarPlaceROP = 1000003401;
/// A bar in the title bar, after the title.
pub const MIMI_MENU_BAR_PLACE_IN_TITLE_BAR_ROP: MimiMenuBarPlaceROP = 1000003402;
/// A bar in the title bar, before the title.
pub const MIMI_MENU_BAR_PLACE_IN_TITLE_BAR_START_ROP: MimiMenuBarPlaceROP = 1000003403;
/// A button at the title bar's start that opens the menus, as Visual
/// Studio's compact menu, leaving the title bar room for document tabs.
pub const MIMI_MENU_BAR_PLACE_BUTTON_IN_TITLE_BAR_ROP: MimiMenuBarPlaceROP = 1000003404;

/// Where the app's windows put their toolbar, as
/// `mitsuami::winui::ToolbarPlace`.
pub type MimiToolbarPlaceROP = i32;
/// On its own row under the title bar, after the menu bar: the default.
pub const MIMI_TOOLBAR_PLACE_BELOW_TITLE_BAR_ROP: MimiToolbarPlaceROP = 1000003411;
/// In the title bar, between the title and the caption buttons, as File
/// Explorer's: after the title, in the middle, or at the end.
pub const MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_START_ROP: MimiToolbarPlaceROP = 1000003412;
pub const MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_CENTER_ROP: MimiToolbarPlaceROP = 1000003413;
pub const MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_END_ROP: MimiToolbarPlaceROP = 1000003414;

/// Where the app's windows open, as `mitsuami::winui::WindowPlacement`.
pub type MimiWindowPlacementROP = i32;
/// Where Windows puts a new window, cascading them: the default.
pub const MIMI_WINDOW_PLACEMENT_SYSTEM_ROP: MimiWindowPlacementROP = 1000003421;
/// Centred on the display's work area, as AppKit opens windows.
pub const MIMI_WINDOW_PLACEMENT_CENTRED_ROP: MimiWindowPlacementROP = 1000003422;

/// A menu bar in the title bar in full screen, as
/// `mitsuami::winui::FullScreenMenuBar`.
pub type MimiFullScreenMenuBarROP = i32;
/// Hidden with the title bar: the default.
pub const MIMI_FULL_SCREEN_MENU_BAR_HIDDEN_ROP: MimiFullScreenMenuBarROP = 1000003431;
/// Shown over the content while the pointer is at the screen's top edge,
/// as macOS shows its menu bar in full screen.
pub const MIMI_FULL_SCREEN_MENU_BAR_AT_TOP_EDGE_ROP: MimiFullScreenMenuBarROP = 1000003432;

/// Runs on a node's `UIElement` (`element`, its `IInspectable *`, borrowed
/// for the call). `userData` is the one it was set with.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiWinUiTweakCallbackROP =
    Option<unsafe extern "C" fn(node: MimiNode, element: *mut c_void, userData: *mut c_void)>;

/// Makes the `UIElement` (its `IInspectable *`) a view hosts, once, when the
/// platform makes its node, with a reference the node takes; NULL: an empty
/// grid. `userData` is the view's.
///
/// It may make no mimi calls: the platform runs it while it changes the
/// tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
pub type PFN_mimiCreateWinUiViewCallbackROP = Option<unsafe extern "C" fn(userData: *mut c_void) -> *mut c_void>;

/// `MimiWinUiViewCreateInfoROP`'s flags: none yet.
pub type MimiWinUiViewCreateFlagsROP = MimiFlags64;

/// What `mimiCreateWinUiViewROP` makes.
#[repr(C)]
pub struct MimiWinUiViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiWinUiViewCreateFlagsROP,
    /// @optional
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateWinUiViewCallbackROP,
}

mitsuami_ffi::mimi_structure!(MimiWinUiViewCreateInfoROP = MIMI_TYPE_WIN_UI_VIEW_CREATE_INFO_ROP);

/// Runs `pfnTweak` on a node's `WinUiWidget` after its other properties are
/// set, and again whenever they change, so what it sets wins: keep it
/// idempotent. A later call replaces it; NULL takes it away. Not for drawn
/// widgets and native views, which have none of mitsuami's widgets.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param node kinds=all
/// @param pfnTweak optional
/// @param userData optional
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWinUiTweakROP(
    node: MimiNode,
    pfnTweak: PFN_mimiWinUiTweakCallbackROP,
    userData: *mut c_void,
) -> MimiResult {
    let user = userData as usize;
    extend::extension_api(&EXTENSION, "mimiSetWinUiTweakROP", &[("node", node.0)], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        use mitsuami::winui::windows_core::Interface;
        let instance = extend::current_instance();
        let tweak = mitsuami::winui::tweak_any(move |element| {
            if let Some(tweak) = pfnTweak
                && extend::is_live(instance)
            {
                extend::mid_turn(|| unsafe { tweak(node, element.as_raw(), user as *mut c_void) });
            }
            Ok(())
        });
        crate::set_tweak(node, tweak)
    })
}

/// Makes a node that hosts a XAML element of the app's, for what no node
/// covers: `pfnCreate` makes it when the platform makes the node, which
/// then owns it. It's as large as WinUI measures it; a layout changes that.
///
/// # Safety
/// `createInfo` points to a valid `MimiWinUiViewCreateInfoROP`; `view` is
/// valid for a write.
///
/// @errors node FUNCTION_UNSUPPORTED
/// @param view kind=MIMI_NODE_KIND_NATIVE_VIEW
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiCreateWinUiViewROP(
    instance: MimiInstance,
    createInfo: *const MimiWinUiViewCreateInfoROP,
    view: *mut MimiNode,
) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiCreateWinUiViewROP", &[("instance", instance.0)], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        let out = unsafe { extend::out_ref(view, "view")? };
        *out = MimiNode::NULL;
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
        extend::reserved_flags(info.flags, "createInfo.flags")?;
        let create = info
            .pfnCreate
            .ok_or_else(|| extend::Error::of("createInfo.pfnCreate", "null", "createInfo.pfnCreate is NULL"))?;
        let user = info.userData as usize;
        let native = mitsuami::winui::NativeView::xaml(move |_| {
            use mitsuami::winui::bindings as w;
            use mitsuami::winui::windows_core::Interface;
            match crate::created(instance, || unsafe { create(user as *mut c_void) }) {
                p if p.is_null() => w::Grid::new()?.cast::<w::UIElement>(),
                // Asked for, not assumed: an object's IInspectable isn't
                // always its IUIElement.
                p => unsafe { mitsuami::winui::windows_core::IInspectable::from_raw(p) }.cast::<w::UIElement>(),
            }
        });
        *out = crate::create_view(instance, info.parent, info.userData, native)?;
        Ok(())
    })
}

/// Where the app's windows put their menu bar, for all of them: set it
/// after making the instance and before running it (`mimiRunInstance`),
/// as WinUI takes it when it starts.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetMenuBarPlaceROP(instance: MimiInstance, place: MimiMenuBarPlaceROP) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetMenuBarPlaceROP", &[("instance", instance.0)], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        use mitsuami::winui::MenuBarPlace;
        extend::instance(instance)?;
        extend::before_run("The menu bar's place")?;
        let place = match place {
            MIMI_MENU_BAR_PLACE_BELOW_TITLE_BAR_ROP => MenuBarPlace::BelowTitleBar,
            MIMI_MENU_BAR_PLACE_IN_TITLE_BAR_ROP => MenuBarPlace::InTitleBar,
            MIMI_MENU_BAR_PLACE_IN_TITLE_BAR_START_ROP => MenuBarPlace::InTitleBarStart,
            MIMI_MENU_BAR_PLACE_BUTTON_IN_TITLE_BAR_ROP => MenuBarPlace::ButtonInTitleBar,
            other => {
                return Err(extend::Error::of(
                    "place",
                    "enum",
                    format!("place is {other}, which isn't a MimiMenuBarPlaceROP"),
                ));
            }
        };
        mitsuami::winui::set_menu_bar_place(place);
        Ok(())
    })
}

/// `text` for a XAML attribute's value: its markup characters escaped,
/// and its line breaks and tabs, which an attribute's value would read as
/// spaces.
fn attribute(text: &str) -> String {
    text.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
        .replace('\n', "&#10;")
        .replace('\r', "&#13;")
        .replace('\t', "&#9;")
}

/// A XAML element the app was given (a tweak's, an `IInspectable *`),
/// borrowed for the call.
///
/// # Safety
/// `element` is null or a live `IInspectable *`, on the UI thread.
unsafe fn element(element: *mut c_void) -> extend::Result<mitsuami::winui::windows_core::IInspectable> {
    use mitsuami::winui::windows_core::{IInspectable, Interface};
    unsafe { IInspectable::from_raw_borrowed(&element) }
        .cloned()
        .ok_or_else(|| extend::Error::of("element", "null", "element is NULL"))
}

/// The error for XAML that didn't take, saying why.
fn xaml_error(what: &str, e: mitsuami::winui::windows_core::Error) -> extend::Error {
    extend::Error::of(what, "xaml", format!("{what} didn't take: {}", e.message()))
}

/// Sets a XAML property of an element (a tweak's, or one inside it) by its
/// name, the value in XAML's own syntax (`"8"`, `"True"`, `"Left"`,
/// `"4,0,4,0"`), as markup sets it: an attached one as
/// `"ScrollViewer.IsScrollInertiaEnabled"`. XAML resolves the name on the
/// element's type and converts the value, so C needs no COM. A property
/// the type hasn't, or a value that isn't one of it, fails, saying why.
/// A value starting with `{` is a markup extension, as in markup. A
/// `{ThemeResource …}` follows the theme live, as markup's does: XAML
/// resolves one only in a style, so it's a setter in a style the element
/// wears, based on the one it had, which every theme resource set on it
/// shares. The app's own classes need XAML metadata C apps haven't:
/// set their properties on the platform's elements inside. A tweak may
/// call it.
///
/// # Safety
/// `element` is a live `IInspectable *` on the instance's thread; `name`
/// and `value` are NUL-terminated strings.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetWinUiPropertyROP(
    element: *mut c_void,
    name: *const std::ffi::c_char,
    value: *const std::ffi::c_char,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiSetWinUiPropertyROP", &[], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        use mitsuami::winui::bindings as w;
        use mitsuami::winui::windows_collections::IVector;
        use mitsuami::winui::windows_core::Interface;
        let object = unsafe { self::element(element)? };
        let name = unsafe { extend::text(name, "name")? };
        let value = unsafe { extend::text(value, "value")? };
        // A style of one setter, which XAML's parser makes as markup does:
        // the property found on the element's type, the value converted.
        // `x:` is declared, as a page declares it, for `{x:Null}`.
        let class = object.GetRuntimeClassName().map_err(|e| xaml_error("element", e))?.to_string_lossy();
        let (namespace, ty) = class.rsplit_once('.').unwrap_or(("Microsoft.UI.Xaml.Controls", &class));
        let style = |setters: &str| {
            format!(
                r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" xmlns:t="using:{namespace}" TargetType="t:{ty}">{setters}</Style>"#
            )
        };
        let value_text = &value;
        let setter = (|| -> mitsuami::winui::windows_core::Result<w::Setter> {
            let style: w::Style = w::XamlReader::Load(&style(&setter(&name, &value)))?.cast()?;
            style.Setters()?.cast::<IVector<w::SetterBase>>()?.GetAt(0)?.cast()
        })()
        .map_err(|e| xaml_error("name and value", e))?;
        let property = setter.Property().map_err(|e| xaml_error("name", e))?;
        if value.trim_start().starts_with("{ThemeResource") {
            return themed::wear(&object, &property, &name, Some(&value), &style);
        }
        let set = (|| {
            let object = object.cast::<w::DependencyObject>()?;
            // `{x:Null}`'s value is null, which windows-rs reads as an error
            // that succeeded.
            let mut value = match setter.Value() {
                Ok(value) => Some(value),
                Err(e) if e.code().is_ok() => None,
                Err(e) => return Err(e),
            };
            // A control's own choice (a `NumberBoxSpinButtonPlacementMode`):
            // the setter keeps its text, for a style to convert as it's
            // applied. Set as text the control refuses it, but has it all the
            // same, and then can't read its own property. An element made in
            // markup has it converted.
            if value.as_ref().is_some_and(|v| boxed(v) == Some(true))
                && object.GetValue(&property).is_ok_and(|now| boxed(&now) == Some(false))
            {
                let made = w::XamlReader::Load(&format!(
                    r#"<t:{ty} xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:x="http://schemas.microsoft.com/winfx/2006/xaml" xmlns:t="using:{namespace}" {}="{}"/>"#,
                    attribute(&name),
                    attribute(value_text)
                ))?;
                value = Some(made.cast::<w::DependencyObject>()?.GetValue(&property)?);
            }
            object.SetValue(&property, value.as_ref())
        })();
        set.map_err(|e| xaml_error("name and value", e))?;
        // A value of its own: the property's theme resource, if it had one,
        // goes from the element's style.
        themed::wear(&object, &property, &name, None, &style)
    })
}

/// Whether a boxed value (a number, a choice, a string) is a string; `None`
/// for an object.
fn boxed(value: &mitsuami::winui::windows_core::IInspectable) -> Option<bool> {
    let class = value.GetRuntimeClassName().ok()?.to_string_lossy();
    Some(class.strip_prefix("Windows.Foundation.IReference`1<")? == "String>")
}

/// A setter for a style's markup.
fn setter(name: &str, value: &str) -> String {
    format!(r#"<Setter Property="{}" Value="{}"/>"#, attribute(name), attribute(value))
}

/// The theme resources C set on elements, which XAML resolves only in a
/// style: each such element wears one of its own, based on the style it
/// had (mitsuami's look, or none), with a setter per theme resource set
/// on it.
mod themed {
    use std::cell::RefCell;

    use mitsuami::winui::bindings as w;
    use mitsuami::winui::windows_core::{IInspectable, IUnknown, Interface, Weak};
    use mitsuami_ffi::extend;

    use super::{setter, xaml_error};

    struct Themed {
        element: Weak<IInspectable>,
        /// The element's identity, its `IUnknown`.
        identity: usize,
        /// The style it wears, which these made.
        worn: w::Style,
        /// The style it had, which `worn` is based on.
        base: Option<w::Style>,
        /// Each theme resource set on it, by its property's name.
        setters: Vec<(String, String)>,
    }

    thread_local! {
        static THEMED: RefCell<Vec<Themed>> = const { RefCell::new(Vec::new()) };
    }

    fn identity(object: &impl Interface) -> mitsuami::winui::windows_core::Result<usize> {
        Ok(object.cast::<IUnknown>()?.as_raw() as usize)
    }

    /// Sets `name` to `value`, a theme resource, in the style `object`
    /// wears, or with none takes it out. `style` makes a style's markup
    /// from its setters'.
    pub(super) fn wear(
        object: &IInspectable,
        property: &w::DependencyProperty,
        name: &str,
        value: Option<&str>,
        style: &dyn Fn(&str) -> String,
    ) -> extend::Result<()> {
        let id = identity(object).map_err(|e| xaml_error("element", e))?;
        let mut entry = THEMED.with(|t| {
            let mut t = t.borrow_mut();
            // Elements gone take their records with them.
            t.retain(|e| e.element.upgrade().is_some());
            t.iter().position(|e| e.identity == id).map(|i| t.swap_remove(i))
        });
        let had = entry.as_ref().is_some_and(|e| e.setters.iter().any(|(n, _)| n == name));
        if value.is_none() && !had {
            if let Some(entry) = entry {
                THEMED.with(|t| t.borrow_mut().push(entry));
            }
            return Ok(());
        }
        let Ok(element) = object.cast::<w::IFrameworkElement>() else {
            return Err(extend::Error::of(
                "element",
                "style",
                "a theme resource needs a style, and element isn't a FrameworkElement",
            ));
        };
        let worn = (|| -> mitsuami::winui::windows_core::Result<()> {
            // The style it wears now: this one's, unless the platform gave it
            // another since (its look changed), which is the base then.
            let current = match element.Style() {
                Ok(style) => Some(style),
                Err(e) if e.code().is_ok() => None,
                Err(e) => return Err(e),
            };
            let ours = match (&current, &entry) {
                (Some(current), Some(entry)) => identity(current)? == identity(&entry.worn)?,
                _ => false,
            };
            let base = if ours { entry.as_ref().and_then(|e| e.base.clone()) } else { current };
            let mut setters = entry.take().map(|e| e.setters).unwrap_or_default();
            setters.retain(|(n, _)| n != name);
            if let Some(value) = value {
                setters.push((name.to_owned(), value.to_owned()));
                // A value of the element's own would hide the style's.
                object.cast::<w::DependencyObject>()?.ClearValue(property)?;
            }
            if setters.is_empty() {
                return element.SetStyle(base.as_ref());
            }
            let markup: String = setters.iter().map(|(n, v)| setter(n, v)).collect();
            let worn: w::Style = w::XamlReader::Load(&style(&markup))?.cast()?;
            if let Some(base) = &base {
                worn.cast::<w::IStyle>()?.SetBasedOn(base)?;
            }
            element.SetStyle(&worn)?;
            entry = Some(Themed { element: object.downgrade()?, identity: id, worn, base, setters });
            Ok(())
        })();
        if let Some(entry) = entry {
            THEMED.with(|t| t.borrow_mut().push(entry));
        }
        worn.map_err(|e| xaml_error("name and value", e))
    }
}

/// Merges a `ResourceDictionary`, in XAML, into an element's resources,
/// as markup's `MergedDictionaries` does: theme resources the element and
/// what's in it then take (a chosen tab in the content's colour). Each
/// call merges another: merge once per element, in a view's `pfnCreate`
/// or the first time a tweak runs, not each time (a tweak runs again
/// after its node's props change).
///
/// # Safety
/// `element` is a live `IInspectable *` on the instance's thread;
/// `resourceDictionaryXaml` is a NUL-terminated string.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiMergeWinUiResourcesROP(
    element: *mut c_void,
    resourceDictionaryXaml: *const std::ffi::c_char,
) -> MimiResult {
    extend::extension_api_mid_turn(&EXTENSION, "mimiMergeWinUiResourcesROP", &[], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        use mitsuami::winui::bindings as w;
        use mitsuami::winui::windows_core::Interface;
        let object = unsafe { self::element(element)? };
        let xaml = unsafe { extend::text(resourceDictionaryXaml, "resourceDictionaryXaml")? };
        let merged = (|| -> mitsuami::winui::windows_core::Result<()> {
            let dictionary: w::ResourceDictionary = w::XamlReader::Load(&xaml)?.cast()?;
            let resources = object.cast::<w::FrameworkElement>()?.Resources()?;
            resources.MergedDictionaries()?.Append(&dictionary)
        })();
        merged.map_err(|e| xaml_error("resourceDictionaryXaml", e))
    })
}

/// Where the app's windows put their toolbar, for all of them: set it after
/// making the instance and before running it, as the menu bar's place.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetToolbarPlaceROP(instance: MimiInstance, place: MimiToolbarPlaceROP) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetToolbarPlaceROP", &[("instance", instance.0)], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        use mitsuami::winui::{ToolbarAlign, ToolbarPlace};
        extend::instance(instance)?;
        extend::before_run("The toolbar's place")?;
        let place = match place {
            MIMI_TOOLBAR_PLACE_BELOW_TITLE_BAR_ROP => ToolbarPlace::BelowTitleBar,
            MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_START_ROP => ToolbarPlace::InTitleBar(ToolbarAlign::Start),
            MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_CENTER_ROP => ToolbarPlace::InTitleBar(ToolbarAlign::Center),
            MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_END_ROP => ToolbarPlace::InTitleBar(ToolbarAlign::End),
            other => {
                return Err(extend::Error::of(
                    "place",
                    "enum",
                    format!("place is {other}, which isn't a MimiToolbarPlaceROP"),
                ));
            }
        };
        mitsuami::winui::set_toolbar_place(place);
        Ok(())
    })
}

/// Where the app's windows open, for all of them: set it after making the
/// instance and before running it. Dialogs are centred on their owner
/// either way.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetWindowPlacementROP(instance: MimiInstance, placement: MimiWindowPlacementROP) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetWindowPlacementROP", &[("instance", instance.0)], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        use mitsuami::winui::WindowPlacement;
        extend::instance(instance)?;
        extend::before_run("Where windows open")?;
        let placement = match placement {
            MIMI_WINDOW_PLACEMENT_SYSTEM_ROP => WindowPlacement::System,
            MIMI_WINDOW_PLACEMENT_CENTRED_ROP => WindowPlacement::Centred,
            other => {
                return Err(extend::Error::of(
                    "placement",
                    "enum",
                    format!("placement is {other}, which isn't a MimiWindowPlacementROP"),
                ));
            }
        };
        mitsuami::winui::set_window_placement(placement);
        Ok(())
    })
}

/// Whether a menu bar in the title bar (`mimiSetMenuBarPlaceROP`) shows in
/// full screen when the pointer reaches the top edge: set it after making
/// the instance and before running it.
///
/// @errors node FUNCTION_UNSUPPORTED
#[unsafe(no_mangle)]
pub extern "C" fn mimiSetFullScreenMenuBarROP(instance: MimiInstance, menuBar: MimiFullScreenMenuBarROP) -> MimiResult {
    extend::extension_api(&EXTENSION, "mimiSetFullScreenMenuBarROP", &[("instance", instance.0)], || {
        crate::running(mitsuami::Toolkit::WinUI)?;
        use mitsuami::winui::FullScreenMenuBar;
        extend::instance(instance)?;
        extend::before_run("The menu bar in full screen")?;
        let menu_bar = match menuBar {
            MIMI_FULL_SCREEN_MENU_BAR_HIDDEN_ROP => FullScreenMenuBar::Hidden,
            MIMI_FULL_SCREEN_MENU_BAR_AT_TOP_EDGE_ROP => FullScreenMenuBar::AtTopEdge,
            other => {
                return Err(extend::Error::of(
                    "menuBar",
                    "enum",
                    format!("menuBar is {other}, which isn't a MimiFullScreenMenuBarROP"),
                ));
            }
        };
        mitsuami::winui::set_full_screen_menu_bar(menu_bar);
        Ok(())
    })
}
