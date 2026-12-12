/* The MIMI_ROP_appkit_native extension to mitsuami's C API. Generated from the crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_APPKIT_NATIVE_H
#define MITSUAMI_ROP_APPKIT_NATIVE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_appkit_native 1
#define MIMI_ROP_appkit_native_SPEC_VERSION 1
#define MIMI_ROP_APPKIT_NATIVE_EXTENSION_NAME "MIMI_ROP_appkit_native"

#define MIMI_TYPE_APP_KIT_VIEW_CREATE_INFO_ROP ((MimiStructureType)1000002001)


typedef struct MimiAppKitViewCreateInfoROP MimiAppKitViewCreateInfoROP;

/**
 * Runs on a node's `NSView *` (`view`, borrowed for the call). `userData` is
 * the one it was set with.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void (*PFN_mimiAppKitTweakCallbackROP)(MimiNode node, void *view, void *userData);

/**
 * Makes the `NSView *` a view hosts, once, when the platform makes its
 * node, with a reference the node takes; NULL: an empty view. `userData`
 * is the view's.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void * (*PFN_mimiCreateAppKitViewCallbackROP)(void *userData);

/**
 * What `mimiCreateAppKitViewROP` makes.
 */
struct MimiAppKitViewCreateInfoROP {
    MimiStructureType type;
    const void *next;
    MimiNode parent;
    /**
     * Given back in its events and to `pfnCreate`.
     */
    void *userData;
    /**
     * Required.
     */
    PFN_mimiCreateAppKitViewCallbackROP pfnCreate;
};

typedef MimiResult (*PFN_mimiSetAppKitTweakROP)(MimiNode node,
                                                PFN_mimiAppKitTweakCallbackROP pfnTweak,
                                                void *userData);
typedef MimiResult (*PFN_mimiCreateAppKitViewROP)(MimiInstance instance,
                                                  const MimiAppKitViewCreateInfoROP *createInfo,
                                                  MimiNode *view);

/**
 * Runs `pfnTweak` on a node's `AppKitWidget` after its other properties are
 * set, and again whenever they change, so what it sets wins: keep it
 * idempotent. A later call replaces it; NULL takes it away. Not for drawn
 * widgets and native views, which have none of mitsuami's widgets.
 */
MIMI_API MimiResult mimiSetAppKitTweakROP(MimiNode node,
                                          PFN_mimiAppKitTweakCallbackROP pfnTweak,
                                          void *userData);

/**
 * Makes a node that hosts a view of the app's, for what no node
 * covers: `pfnCreate` makes it when the platform makes the node, which
 * then owns it. It's as large as AppKit measures it; a layout changes that.
 *
 * `createInfo` points to a valid `MimiAppKitViewCreateInfoROP`; `view` is
 * valid for a write.
 */
MIMI_API MimiResult mimiCreateAppKitViewROP(MimiInstance instance,
                                            const MimiAppKitViewCreateInfoROP *createInfo,
                                            MimiNode *view);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_APPKIT_NATIVE_H */
