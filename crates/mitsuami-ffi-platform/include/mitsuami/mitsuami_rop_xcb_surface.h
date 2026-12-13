/* The MIMI_ROP_xcb_surface extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_XCB_SURFACE_H
#define MITSUAMI_ROP_XCB_SURFACE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_xcb_surface 1
#define MIMI_ROP_xcb_surface_SPEC_VERSION 1
#define MIMI_ROP_XCB_SURFACE_EXTENSION_NAME "MIMI_ROP_xcb_surface"

#define MIMI_TYPE_XCB_SURFACE_ROP ((MimiStructureType)1000007001)

typedef struct MimiXcbSurfaceROP MimiXcbSurfaceROP;

/**
 * A surface's XCB handles: valid while the `MimiSurface` is acquired.
 */
struct MimiXcbSurfaceROP {
  MimiStructureType type;
  void* next;
  /**
   * The `xcb_connection_t *`.
   */
  void* connection;
  /**
   * The `xcb_window_t`.
   */
  uint32_t window;
};

typedef MimiResult (*PFN_mimiGetXcbSurfaceROP)(MimiSurface surface,
                                               MimiXcbSurfaceROP* handles);

/**
 * A surface's XCB handles, from any thread:
 * `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't an XCB surface.
 *
 * `handles` points to a `MimiXcbSurfaceROP`, its `type` set.
 */
MIMI_API MimiResult mimiGetXcbSurfaceROP(MimiSurface surface,
                                         MimiXcbSurfaceROP* handles);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_XCB_SURFACE_H */
