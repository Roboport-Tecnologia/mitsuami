/* The MIMI_ROP_winui_native extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_WINUI_NATIVE_H
#define MITSUAMI_ROP_WINUI_NATIVE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_winui_native 1
#define MIMI_ROP_winui_native_SPEC_VERSION 1
#define MIMI_ROP_WINUI_NATIVE_EXTENSION_NAME "MIMI_ROP_winui_native"

#define MIMI_TYPE_WIN_UI_VIEW_CREATE_INFO_ROP ((MimiStructureType)1000003001)

/**
 * Where the app's windows put the menu bar `mimiSetMenuBar` gives them,
 * as `mitsuami::winui::MenuBarPlace`. Its values are in the extension's
 * thousand, as all its values are.
 */
typedef int32_t MimiMenuBarPlaceROP;
enum {
  /**
   * A bar under the title bar, Windows' default.
   */
  MIMI_MENU_BAR_PLACE_BELOW_TITLE_BAR_ROP = 1000003401,
  /**
   * A bar in the title bar, after the title.
   */
  MIMI_MENU_BAR_PLACE_IN_TITLE_BAR_ROP = 1000003402,
  /**
   * A bar in the title bar, before the title.
   */
  MIMI_MENU_BAR_PLACE_IN_TITLE_BAR_START_ROP = 1000003403,
  /**
   * A button at the title bar's start that opens the menus, as Visual
   * Studio's compact menu, leaving the title bar room for document tabs.
   */
  MIMI_MENU_BAR_PLACE_BUTTON_IN_TITLE_BAR_ROP = 1000003404
};

/**
 * Where the app's windows put their toolbar, as
 * `mitsuami::winui::ToolbarPlace`.
 */
typedef int32_t MimiToolbarPlaceROP;
enum {
  /**
   * On its own row under the title bar, after the menu bar: the default.
   */
  MIMI_TOOLBAR_PLACE_BELOW_TITLE_BAR_ROP = 1000003411,
  /**
   * In the title bar, between the title and the caption buttons, as File
   * Explorer's: after the title, in the middle, or at the end.
   */
  MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_START_ROP = 1000003412,
  MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_CENTER_ROP = 1000003413,
  MIMI_TOOLBAR_PLACE_IN_TITLE_BAR_END_ROP = 1000003414
};

/**
 * Where the app's windows open, as `mitsuami::winui::WindowPlacement`.
 */
typedef int32_t MimiWindowPlacementROP;
enum {
  /**
   * Where Windows puts a new window, cascading them: the default.
   */
  MIMI_WINDOW_PLACEMENT_SYSTEM_ROP = 1000003421,
  /**
   * Centred on the display's work area, as AppKit opens windows.
   */
  MIMI_WINDOW_PLACEMENT_CENTRED_ROP = 1000003422
};

/**
 * A menu bar in the title bar in full screen, as
 * `mitsuami::winui::FullScreenMenuBar`.
 */
typedef int32_t MimiFullScreenMenuBarROP;
enum {
  /**
   * Hidden with the title bar: the default.
   */
  MIMI_FULL_SCREEN_MENU_BAR_HIDDEN_ROP = 1000003431,
  /**
   * Shown over the content while the pointer is at the screen's top edge,
   * as macOS shows its menu bar in full screen.
   */
  MIMI_FULL_SCREEN_MENU_BAR_AT_TOP_EDGE_ROP = 1000003432
};

/**
 * `MimiWinUiViewCreateInfoROP`'s flags: none yet.
 */
typedef MimiFlags64 MimiWinUiViewCreateFlagsROP;

typedef struct MimiWinUiViewCreateInfoROP MimiWinUiViewCreateInfoROP;

/**
 * Runs on a node's `UIElement` (`element`, its `IInspectable *`, borrowed
 * for the call). `userData` is the one it was set with.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void (*PFN_mimiWinUiTweakCallbackROP)(MimiNode node, void* element,
                                              void* userData);

/**
 * Makes the `UIElement` (its `IInspectable *`) a view hosts, once, when the
 * platform makes its node, with a reference the node takes; NULL: an empty
 * grid. `userData` is the view's.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void* (*PFN_mimiCreateWinUiViewCallbackROP)(void* userData);

/**
 * What `mimiCreateWinUiViewROP` makes.
 */
struct MimiWinUiViewCreateInfoROP {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiWinUiViewCreateFlagsROP flags;
  MimiNode parent;
  /**
   * Given back in its events and to `pfnCreate`.
   */
  void* userData;
  /**
   * Required.
   */
  PFN_mimiCreateWinUiViewCallbackROP pfnCreate;
};

typedef MimiResult (*PFN_mimiSetWinUiTweakROP)(
    MimiNode node, PFN_mimiWinUiTweakCallbackROP pfnTweak, void* userData);
typedef MimiResult (*PFN_mimiCreateWinUiViewROP)(
    MimiInstance instance, const MimiWinUiViewCreateInfoROP* createInfo,
    MimiNode* view);
typedef MimiResult (*PFN_mimiSetMenuBarPlaceROP)(MimiInstance instance,
                                                 MimiMenuBarPlaceROP place);
typedef MimiResult (*PFN_mimiSetWinUiPropertyROP)(void* element,
                                                  const char* name,
                                                  const char* value);
typedef MimiResult (*PFN_mimiMergeWinUiResourcesROP)(
    void* element, const char* resourceDictionaryXaml);
typedef MimiResult (*PFN_mimiSetToolbarPlaceROP)(MimiInstance instance,
                                                 MimiToolbarPlaceROP place);
typedef MimiResult (*PFN_mimiSetWindowPlacementROP)(
    MimiInstance instance, MimiWindowPlacementROP placement);
typedef MimiResult (*PFN_mimiSetFullScreenMenuBarROP)(
    MimiInstance instance, MimiFullScreenMenuBarROP menuBar);

/**
 * Runs `pfnTweak` on a node's `WinUiWidget` after its other properties are
 * set, and again whenever they change, so what it sets wins: keep it
 * idempotent. A later call replaces it; NULL takes it away. Not for drawn
 * widgets and native views, which have none of mitsuami's widgets.
 */
MIMI_API MimiResult mimiSetWinUiTweakROP(MimiNode node,
                                         PFN_mimiWinUiTweakCallbackROP pfnTweak,
                                         void* userData);

/**
 * Makes a node that hosts a XAML element of the app's, for what no node
 * covers: `pfnCreate` makes it when the platform makes the node, which
 * then owns it. It's as large as WinUI measures it; a layout changes that.
 *
 * `createInfo` points to a valid `MimiWinUiViewCreateInfoROP`; `view` is
 * valid for a write.
 */
MIMI_API MimiResult mimiCreateWinUiViewROP(
    MimiInstance instance, const MimiWinUiViewCreateInfoROP* createInfo,
    MimiNode* view);

/**
 * Where the app's windows put their menu bar, for all of them: set it
 * after making the instance and before running it (`mimiRunInstance`),
 * as WinUI takes it when it starts.
 */
MIMI_API MimiResult mimiSetMenuBarPlaceROP(MimiInstance instance,
                                           MimiMenuBarPlaceROP place);

/**
 * Sets a XAML property of an element (a tweak's, or one inside it) by its
 * name, the value in XAML's own syntax (`"8"`, `"True"`, `"Left"`,
 * `"4,0,4,0"`), as markup sets it: an attached one as
 * `"ScrollViewer.IsScrollInertiaEnabled"`. XAML resolves the name on the
 * element's type and converts the value, so C needs no COM. A property
 * the type hasn't, or a value that isn't one of it, fails, saying why.
 * A value starting with `{` is a markup extension, as in markup. A
 * `{ThemeResource …}` follows the theme live, as markup's does: XAML
 * resolves one only in a style, so it's a setter in a style the element
 * wears, based on the one it had, which every theme resource set on it
 * shares. The app's own classes need XAML metadata C apps haven't:
 * set their properties on the platform's elements inside. A tweak may
 * call it.
 *
 * `element` is a live `IInspectable *` on the instance's thread; `name`
 * and `value` are NUL-terminated strings.
 */
MIMI_API MimiResult mimiSetWinUiPropertyROP(void* element, const char* name,
                                            const char* value);

/**
 * Merges a `ResourceDictionary`, in XAML, into an element's resources,
 * as markup's `MergedDictionaries` does: theme resources the element and
 * what's in it then take (a chosen tab in the content's colour). Each
 * call merges another: merge once per element, in a view's `pfnCreate`
 * or the first time a tweak runs, not each time (a tweak runs again
 * after its node's props change).
 *
 * `element` is a live `IInspectable *` on the instance's thread;
 * `resourceDictionaryXaml` is a NUL-terminated string.
 */
MIMI_API MimiResult
mimiMergeWinUiResourcesROP(void* element, const char* resourceDictionaryXaml);

/**
 * Where the app's windows put their toolbar, for all of them: set it after
 * making the instance and before running it, as the menu bar's place.
 */
MIMI_API MimiResult mimiSetToolbarPlaceROP(MimiInstance instance,
                                           MimiToolbarPlaceROP place);

/**
 * Where the app's windows open, for all of them: set it after making the
 * instance and before running it. Dialogs are centred on their owner
 * either way.
 */
MIMI_API MimiResult mimiSetWindowPlacementROP(MimiInstance instance,
                                              MimiWindowPlacementROP placement);

/**
 * Whether a menu bar in the title bar (`mimiSetMenuBarPlaceROP`) shows in
 * full screen when the pointer reaches the top edge: set it after making
 * the instance and before running it.
 */
MIMI_API MimiResult mimiSetFullScreenMenuBarROP(
    MimiInstance instance, MimiFullScreenMenuBarROP menuBar);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_WINUI_NATIVE_H */
