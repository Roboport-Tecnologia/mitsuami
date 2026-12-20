/* The MIMI_ROP_win32_native extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_WIN32_NATIVE_H
#define MITSUAMI_ROP_WIN32_NATIVE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_win32_native 1
#define MIMI_ROP_win32_native_SPEC_VERSION 1
#define MIMI_ROP_WIN32_NATIVE_EXTENSION_NAME "MIMI_ROP_win32_native"

/**
 * Runs on a node's window (`hwnd`, its `HWND`, borrowed for the call),
 * to send it the messages its class takes: a button's `BUTTON`, a
 * field's `EDIT`, a list's `SysListView32`, a container's host of
 * mitsuami's own. `userData` is the one it was set with.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void (*PFN_mimiWin32TweakCallbackROP)(MimiNode node, void* hwnd,
                                              void* userData);

typedef MimiResult (*PFN_mimiSetWin32TweakROP)(
    MimiNode node, PFN_mimiWin32TweakCallbackROP pfnTweak, void* userData);

/**
 * Runs `pfnTweak` on a node's window after its other properties are
 * set, and again whenever they change, so what it sets wins: keep it
 * idempotent. A later call replaces it; NULL takes it away. Not for drawn
 * widgets and native views, which have none of mitsuami's widgets.
 */
MIMI_API MimiResult mimiSetWin32TweakROP(MimiNode node,
                                         PFN_mimiWin32TweakCallbackROP pfnTweak,
                                         void* userData);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_WIN32_NATIVE_H */
