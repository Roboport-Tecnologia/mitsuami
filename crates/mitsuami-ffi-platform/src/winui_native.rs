//! `MIMI_ROP_winui_native`: on Windows, a node's own `UIElement` to
//! tweak, and XAML elements the app makes, as nodes.

use std::ffi::c_void;

use mitsuami_ffi::extend::{self, Extension};
use mitsuami_ffi::{MimiInstance, MimiNode, MimiResult, MimiStructureType};

pub static EXTENSION: Extension = Extension {
    name: "MIMI_ROP_winui_native",
    version: 1,
    number: 4,
    requires: &[],
    functions: &[
        mitsuami_ffi::function!(mimiSetWinUiTweakROP),
        mitsuami_ffi::function!(mimiCreateWinUiViewROP),
        mitsuami_ffi::function!(mimiSetMenuBarPlaceROP),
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

/// What `mimiCreateWinUiViewROP` makes.
#[repr(C)]
pub struct MimiWinUiViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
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
        let out = unsafe { extend::out_ref(view, "view")? };
        let (info, _) = unsafe { extend::input(createInfo, "createInfo", &[])? };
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
        use mitsuami::winui::MenuBarPlace;
        extend::instance_ui(instance)?;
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

/// `text` for a XAML attribute's value: its markup characters escaped.
fn attribute(text: &str) -> String {
    text.replace('&', "&amp;").replace('<', "&lt;").replace('>', "&gt;").replace('"', "&quot;")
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
/// A tweak may call it.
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
        use mitsuami::winui::bindings as w;
        use mitsuami::winui::windows_collections::IVector;
        use mitsuami::winui::windows_core::Interface;
        let object = unsafe { self::element(element)? };
        let name = unsafe { extend::text(name, "name")? };
        let value = unsafe { extend::text(value, "value")? };
        // A style of one setter, which XAML's parser makes as markup does:
        // the property found on the element's type, the value converted.
        let class = object.GetRuntimeClassName().map_err(|e| xaml_error("element", e))?.to_string_lossy();
        let (namespace, ty) = class.rsplit_once('.').unwrap_or(("Microsoft.UI.Xaml.Controls", &class));
        let xaml = format!(
            r#"<Style xmlns="http://schemas.microsoft.com/winfx/2006/xaml/presentation" xmlns:t="using:{namespace}" TargetType="t:{ty}"><Setter Property="{}" Value="{}"/></Style>"#,
            attribute(&name),
            attribute(&value)
        );
        let setter = (|| -> mitsuami::winui::windows_core::Result<w::Setter> {
            let style: w::Style = w::XamlReader::Load(&xaml)?.cast()?;
            style.Setters()?.cast::<IVector<w::SetterBase>>()?.GetAt(0)?.cast()
        })()
        .map_err(|e| xaml_error("name and value", e))?;
        let set = (|| object.cast::<w::DependencyObject>()?.SetValue(&setter.Property()?, &setter.Value()?))();
        set.map_err(|e| xaml_error("name and value", e))
    })
}

/// Merges a `ResourceDictionary`, in XAML, into an element's resources,
/// as markup's `MergedDictionaries` does: theme resources the element and
/// what's in it then take (a chosen tab in the content's colour). A tweak
/// may call it.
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
