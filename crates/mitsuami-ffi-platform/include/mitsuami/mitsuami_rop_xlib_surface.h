/* The MIMI_ROP_xlib_surface extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_XLIB_SURFACE_H
#define MITSUAMI_ROP_XLIB_SURFACE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_xlib_surface 1
#define MIMI_ROP_xlib_surface_SPEC_VERSION 1
#define MIMI_ROP_XLIB_SURFACE_EXTENSION_NAME "MIMI_ROP_xlib_surface"

#define MIMI_TYPE_XLIB_SURFACE_ROP ((MimiStructureType)1000006001)

typedef struct MimiXlibSurfaceROP MimiXlibSurfaceROP;

/**
 * A surface's Xlib handles: valid while the `MimiSurface` is acquired.
 */
struct MimiXlibSurfaceROP {
  MimiStructureType type;
  void* next;
  /**
   * The `Display *`.
   */
  void* display;
  /**
   * The `Window`.
   */
  uint64_t window;
};

typedef MimiResult (*PFN_mimiGetXlibSurfaceROP)(MimiSurface surface,
                                                MimiXlibSurfaceROP* handles);

/**
 * A surface's Xlib handles, from any thread:
 * `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't an Xlib surface.
 *
 * `handles` points to a `MimiXlibSurfaceROP`, its `type` set.
 */
MIMI_API MimiResult mimiGetXlibSurfaceROP(MimiSurface surface,
                                          MimiXlibSurfaceROP* handles);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_XLIB_SURFACE_H */
