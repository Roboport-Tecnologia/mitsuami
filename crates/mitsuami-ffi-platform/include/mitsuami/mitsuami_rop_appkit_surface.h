/* The MIMI_ROP_appkit_surface extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_APPKIT_SURFACE_H
#define MITSUAMI_ROP_APPKIT_SURFACE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_appkit_surface 1
#define MIMI_ROP_appkit_surface_SPEC_VERSION 1
#define MIMI_ROP_APPKIT_SURFACE_EXTENSION_NAME "MIMI_ROP_appkit_surface"

#define MIMI_TYPE_APP_KIT_SURFACE_ROP ((MimiStructureType)1000008001)

typedef struct MimiAppKitSurfaceROP MimiAppKitSurfaceROP;

/**
 * A surface's `NSView *`: valid while the `MimiSurface` is acquired.
 */
struct MimiAppKitSurfaceROP {
  MimiStructureType type;
  void* next;
  /**
   * The `NSView *`.
   */
  void* view;
};

typedef MimiResult (*PFN_mimiGetAppKitSurfaceROP)(
    MimiSurface surface, MimiAppKitSurfaceROP* handles);

/**
 * A surface's `NSView`, from any thread: `MIMI_ERROR_FEATURE_UNSUPPORTED`
 * if it isn't an AppKit surface.
 *
 * `handles` points to a `MimiAppKitSurfaceROP`, its `type` set.
 */
MIMI_API MimiResult mimiGetAppKitSurfaceROP(MimiSurface surface,
                                            MimiAppKitSurfaceROP* handles);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_APPKIT_SURFACE_H */
