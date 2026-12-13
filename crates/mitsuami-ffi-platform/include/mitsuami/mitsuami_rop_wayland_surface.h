/* The MIMI_ROP_wayland_surface extension to mitsuami's C API. Generated from
 * the crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_WAYLAND_SURFACE_H
#define MITSUAMI_ROP_WAYLAND_SURFACE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_wayland_surface 1
#define MIMI_ROP_wayland_surface_SPEC_VERSION 1
#define MIMI_ROP_WAYLAND_SURFACE_EXTENSION_NAME "MIMI_ROP_wayland_surface"

#define MIMI_TYPE_WAYLAND_SURFACE_ROP ((MimiStructureType)1000005001)

typedef struct MimiWaylandSurfaceROP MimiWaylandSurfaceROP;

/**
 * A surface's Wayland handles: valid while the `MimiSurface` is acquired.
 */
struct MimiWaylandSurfaceROP {
  MimiStructureType type;
  void* next;
  /**
   * The `wl_display *`.
   */
  void* display;
  /**
   * The `wl_surface *`.
   */
  void* surface;
};

typedef MimiResult (*PFN_mimiGetWaylandSurfaceROP)(
    MimiSurface surface, MimiWaylandSurfaceROP* handles);

/**
 * A surface's Wayland handles, from any thread:
 * `MIMI_ERROR_FEATURE_UNSUPPORTED` if it isn't a Wayland surface (an X11
 * session's: try `MIMI_ROP_xlib_surface`).
 *
 * `handles` points to a `MimiWaylandSurfaceROP`, its `type` set.
 */
MIMI_API MimiResult mimiGetWaylandSurfaceROP(MimiSurface surface,
                                             MimiWaylandSurfaceROP* handles);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_WAYLAND_SURFACE_H */
