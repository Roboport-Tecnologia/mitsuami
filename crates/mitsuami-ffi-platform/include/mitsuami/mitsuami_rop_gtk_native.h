/* The MIMI_ROP_gtk_native extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_GTK_NATIVE_H
#define MITSUAMI_ROP_GTK_NATIVE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_gtk_native 1
#define MIMI_ROP_gtk_native_SPEC_VERSION 1
#define MIMI_ROP_GTK_NATIVE_EXTENSION_NAME "MIMI_ROP_gtk_native"

#define MIMI_TYPE_GTK_VIEW_CREATE_INFO_ROP ((MimiStructureType)1000001001)

/**
 * `MimiGtkViewCreateInfoROP`'s flags: none yet.
 */
typedef MimiFlags64 MimiGtkViewCreateFlagsROP;

typedef struct MimiGtkViewCreateInfoROP MimiGtkViewCreateInfoROP;

/**
 * Runs on a node's `GtkWidget *` (`widget`, borrowed for the call): the
 * control itself, a list's or text area's own view and not the scrolled
 * window around it, a group's card. `userData` is the one it was set with.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void (*PFN_mimiGtkTweakCallbackROP)(MimiNode node, void* widget,
                                            void* userData);

/**
 * Makes the `GtkWidget *` a view hosts, once, when the platform makes its
 * node, as `gtk_*_new` returns it (a floating reference, which the node
 * takes); NULL: an empty box. `userData` is the view's.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void* (*PFN_mimiCreateGtkViewCallbackROP)(void* userData);

/**
 * What `mimiCreateGtkViewROP` makes.
 */
struct MimiGtkViewCreateInfoROP {
  MimiStructureType type;
  const void* next;
  /**
   * Reserved: 0.
   */
  MimiGtkViewCreateFlagsROP flags;
  MimiNode parent;
  /**
   * Given back in its events and to `pfnCreate`.
   */
  void* userData;
  /**
   * Required.
   */
  PFN_mimiCreateGtkViewCallbackROP pfnCreate;
};

typedef MimiResult (*PFN_mimiSetGtkTweakROP)(
    MimiNode node, PFN_mimiGtkTweakCallbackROP pfnTweak, void* userData);
typedef MimiResult (*PFN_mimiCreateGtkViewROP)(
    MimiInstance instance, const MimiGtkViewCreateInfoROP* createInfo,
    MimiNode* view);

/**
 * Runs `pfnTweak` on a node's `GtkWidget` after its other properties are
 * set, and again whenever they change, so what it sets wins: keep it
 * idempotent. A later call replaces it; NULL takes it away. Not for drawn
 * widgets and native views, which have none of mitsuami's widgets.
 */
MIMI_API MimiResult mimiSetGtkTweakROP(MimiNode node,
                                       PFN_mimiGtkTweakCallbackROP pfnTweak,
                                       void* userData);

/**
 * Makes a node that hosts a GTK widget of the app's, for what no node
 * covers: `pfnCreate` makes it when the platform makes the node, which
 * then owns it. It's as large as GTK measures it; a layout changes that.
 *
 * `createInfo` points to a valid `MimiGtkViewCreateInfoROP`; `view` is
 * valid for a write.
 */
MIMI_API MimiResult mimiCreateGtkViewROP(
    MimiInstance instance, const MimiGtkViewCreateInfoROP* createInfo,
    MimiNode* view);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_GTK_NATIVE_H */
