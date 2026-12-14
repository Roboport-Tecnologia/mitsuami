//! The MIMI_ROP_winui_native extension to mitsuami's C API, declared for Rust: for a plug-in that
//! builds on it. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit.

#![allow(unused_imports)]

use core::ffi::{CStr, c_char, c_void};

use crate::*;

/// The extension's name: what an instance enables it by.
pub const EXTENSION_NAME: &CStr = c"MIMI_ROP_winui_native";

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

/// `MimiWinUiViewCreateInfoROP`'s flags: none yet.
pub type MimiWinUiViewCreateFlagsROP = MimiFlags64;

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
#[derive(Clone, Copy)]
pub struct MimiWinUiViewCreateInfoROP {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    /// Reserved: 0.
    pub flags: MimiWinUiViewCreateFlagsROP,
    pub parent: MimiNode,
    /// Given back in its events and to `pfnCreate`.
    pub userData: *mut c_void,
    /// Required.
    pub pfnCreate: PFN_mimiCreateWinUiViewCallbackROP,
}

impl Default for MimiWinUiViewCreateInfoROP {
    fn default() -> MimiWinUiViewCreateInfoROP {
        MimiWinUiViewCreateInfoROP { r#type: MIMI_TYPE_WIN_UI_VIEW_CREATE_INFO_ROP, ..unsafe { core::mem::zeroed() } }
    }
}

/// The extension's functions, as an instance that enabled it has them.
#[derive(Clone, Copy)]
pub struct Functions {
    /// Makes a node that hosts a XAML element of the app's, for what no node
    /// covers: `pfnCreate` makes it when the platform makes the node, which
    /// then owns it. It's as large as WinUI measures it; a layout changes that.
    ///
    /// `createInfo` points to a valid `MimiWinUiViewCreateInfoROP`; `view` is
    /// valid for a write.
    pub mimiCreateWinUiViewROP: unsafe extern "C" fn(
        instance: MimiInstance,
        createInfo: *const MimiWinUiViewCreateInfoROP,
        view: *mut MimiNode,
    ) -> MimiResult,
    /// Merges a `ResourceDictionary`, in XAML, into an element's resources,
    /// as markup's `MergedDictionaries` does: theme resources the element and
    /// what's in it then take (a chosen tab in the content's colour). Each
    /// call merges another: merge once per element, in a view's `pfnCreate`
    /// or the first time a tweak runs, not each time (a tweak runs again
    /// after its node's props change).
    ///
    /// `element` is a live `IInspectable *` on the instance's thread;
    /// `resourceDictionaryXaml` is a NUL-terminated string.
    pub mimiMergeWinUiResourcesROP:
        unsafe extern "C" fn(element: *mut c_void, resourceDictionaryXaml: *const c_char) -> MimiResult,
    /// Whether a menu bar in the title bar (`mimiSetMenuBarPlaceROP`) shows in
    /// full screen when the pointer reaches the top edge: set it after making
    /// the instance and before running it.
    pub mimiSetFullScreenMenuBarROP:
        unsafe extern "C" fn(instance: MimiInstance, menuBar: MimiFullScreenMenuBarROP) -> MimiResult,
    /// Where the app's windows put their menu bar, for all of them: set it
    /// after making the instance and before running it (`mimiRunInstance`),
    /// as WinUI takes it when it starts.
    pub mimiSetMenuBarPlaceROP: unsafe extern "C" fn(instance: MimiInstance, place: MimiMenuBarPlaceROP) -> MimiResult,
    /// Where the app's windows put their toolbar, for all of them: set it after
    /// making the instance and before running it, as the menu bar's place.
    pub mimiSetToolbarPlaceROP: unsafe extern "C" fn(instance: MimiInstance, place: MimiToolbarPlaceROP) -> MimiResult,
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
    /// `element` is a live `IInspectable *` on the instance's thread; `name`
    /// and `value` are NUL-terminated strings.
    pub mimiSetWinUiPropertyROP:
        unsafe extern "C" fn(element: *mut c_void, name: *const c_char, value: *const c_char) -> MimiResult,
    /// Runs `pfnTweak` on a node's `WinUiWidget` after its other properties are
    /// set, and again whenever they change, so what it sets wins: keep it
    /// idempotent. A later call replaces it; NULL takes it away. Not for drawn
    /// widgets and native views, which have none of mitsuami's widgets.
    pub mimiSetWinUiTweakROP: unsafe extern "C" fn(
        node: MimiNode,
        pfnTweak: PFN_mimiWinUiTweakCallbackROP,
        userData: *mut c_void,
    ) -> MimiResult,
    /// Where the app's windows open, for all of them: set it after making the
    /// instance and before running it. Dialogs are centred on their owner
    /// either way.
    pub mimiSetWindowPlacementROP:
        unsafe extern "C" fn(instance: MimiInstance, placement: MimiWindowPlacementROP) -> MimiResult,
}

impl Functions {
    /// The extension's functions, from `instance`: what
    /// `mimiGetInstanceProcAddr` answered for the first it doesn't have (the instance
    /// didn't enable the extension, or the library hasn't it).
    pub fn load(instance: MimiInstance) -> core::result::Result<Functions, MimiResult> {
        let find = |name: &'static CStr| {
            let mut function: PFN_mimiVoidFunction = None;
            let result = unsafe { (api().mimiGetInstanceProcAddr)(instance, name.as_ptr(), &mut function) };
            function.ok_or(if result < 0 { result } else { MIMI_ERROR_FUNCTION_UNSUPPORTED })
        };
        Ok(Functions {
            mimiCreateWinUiViewROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        instance: MimiInstance,
                        createInfo: *const MimiWinUiViewCreateInfoROP,
                        view: *mut MimiNode,
                    ) -> MimiResult,
                >(find(c"mimiCreateWinUiViewROP")?)
            },
            mimiMergeWinUiResourcesROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(element: *mut c_void, resourceDictionaryXaml: *const c_char) -> MimiResult,
                >(find(c"mimiMergeWinUiResourcesROP")?)
            },
            mimiSetFullScreenMenuBarROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, menuBar: MimiFullScreenMenuBarROP) -> MimiResult,
                >(find(c"mimiSetFullScreenMenuBarROP")?)
            },
            mimiSetMenuBarPlaceROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, place: MimiMenuBarPlaceROP) -> MimiResult,
                >(find(c"mimiSetMenuBarPlaceROP")?)
            },
            mimiSetToolbarPlaceROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, place: MimiToolbarPlaceROP) -> MimiResult,
                >(find(c"mimiSetToolbarPlaceROP")?)
            },
            mimiSetWinUiPropertyROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(element: *mut c_void, name: *const c_char, value: *const c_char) -> MimiResult,
                >(find(c"mimiSetWinUiPropertyROP")?)
            },
            mimiSetWinUiTweakROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(
                        node: MimiNode,
                        pfnTweak: PFN_mimiWinUiTweakCallbackROP,
                        userData: *mut c_void,
                    ) -> MimiResult,
                >(find(c"mimiSetWinUiTweakROP")?)
            },
            mimiSetWindowPlacementROP: unsafe {
                core::mem::transmute::<
                    unsafe extern "C" fn(),
                    unsafe extern "C" fn(instance: MimiInstance, placement: MimiWindowPlacementROP) -> MimiResult,
                >(find(c"mimiSetWindowPlacementROP")?)
            },
        })
    }
}
