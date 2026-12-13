/* The MIMI_ROP_win32_surface extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_WIN32_SURFACE_H
#define MITSUAMI_ROP_WIN32_SURFACE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_win32_surface 1
#define MIMI_ROP_win32_surface_SPEC_VERSION 1
#define MIMI_ROP_WIN32_SURFACE_EXTENSION_NAME "MIMI_ROP_win32_surface"

#define MIMI_TYPE_WIN32_SURFACE_ROP ((MimiStructureType)1000009001)

typedef struct MimiWin32SurfaceROP MimiWin32SurfaceROP;

/**
 * A surface's window: valid while the `MimiSurface` is acquired.
 */
struct MimiWin32SurfaceROP {
  MimiStructureType type;
  void* next;
  /**
   * The `HWND`.
   */
  void* hwnd;
  /**
   * The `HINSTANCE`; NULL if the platform gave none.
   */
  void* hinstance;
};

typedef MimiResult (*PFN_mimiGetWin32SurfaceROP)(MimiSurface surface,
                                                 MimiWin32SurfaceROP* handles);

/**
 * A surface's window, from any thread: `MIMI_ERROR_FEATURE_UNSUPPORTED` if
 * it isn't a Win32 surface.
 *
 * `handles` points to a `MimiWin32SurfaceROP`, its `type` set.
 */
MIMI_API MimiResult mimiGetWin32SurfaceROP(MimiSurface surface,
                                           MimiWin32SurfaceROP* handles);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_WIN32_SURFACE_H */
