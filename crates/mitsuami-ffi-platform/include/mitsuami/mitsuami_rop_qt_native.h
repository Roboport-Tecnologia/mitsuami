/* The MIMI_ROP_qt_native extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_QT_NATIVE_H
#define MITSUAMI_ROP_QT_NATIVE_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_qt_native 1
#define MIMI_ROP_qt_native_SPEC_VERSION 1
#define MIMI_ROP_QT_NATIVE_EXTENSION_NAME "MIMI_ROP_qt_native"

#define MIMI_TYPE_QT_VIEW_CREATE_INFO_ROP ((MimiStructureType)1000004001)

typedef struct MimiQtViewCreateInfoROP MimiQtViewCreateInfoROP;

/**
 * Runs on a node's `QObject *` (`item`, its `QQuickItem`, borrowed for the
 * call). `userData` is the one it was set with.
 *
 * It may make no mimi calls: the platform runs it while it changes the
 * tree, and they fail with `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void (*PFN_mimiQtTweakCallbackROP)(MimiNode node, void* item,
                                           void* userData);

/**
 * Makes the `QObject *` (a `QQuickItem`) a view hosts, once, when the
 * platform makes its node, which then owns it: `mimiLoadQmlROP` makes one
 * from QML. NULL: an empty item. `userData` is the view's.
 *
 * It may make no mimi calls but `mimiLoadQmlROP`: the platform runs it
 * while it changes the tree, and they fail with
 * `MIMI_ERROR_CALL_ORDER_INVALID`.
 */
typedef void* (*PFN_mimiCreateQtViewCallbackROP)(void* userData);

/**
 * What `mimiCreateQtViewROP` makes.
 */
struct MimiQtViewCreateInfoROP {
  MimiStructureType type;
  const void* next;
  MimiNode parent;
  /**
   * Given back in its events and to `pfnCreate`.
   */
  void* userData;
  /**
   * Required.
   */
  PFN_mimiCreateQtViewCallbackROP pfnCreate;
};

typedef MimiResult (*PFN_mimiSetQtTweakROP)(MimiNode node,
                                            PFN_mimiQtTweakCallbackROP pfnTweak,
                                            void* userData);
typedef MimiResult (*PFN_mimiCreateQtViewROP)(
    MimiInstance instance, const MimiQtViewCreateInfoROP* createInfo,
    MimiNode* view);
typedef MimiResult (*PFN_mimiLoadQmlROP)(MimiInstance instance, const char* qml,
                                         void** item);

/**
 * Runs `pfnTweak` on a node's `QtWidget` after its other properties are
 * set, and again whenever they change, so what it sets wins: keep it
 * idempotent. A later call replaces it; NULL takes it away. Not for drawn
 * widgets and native views, which have none of mitsuami's widgets.
 */
MIMI_API MimiResult mimiSetQtTweakROP(MimiNode node,
                                      PFN_mimiQtTweakCallbackROP pfnTweak,
                                      void* userData);

/**
 * Makes a node that hosts a QML item of the app's, for what no node
 * covers: `pfnCreate` makes it when the platform makes the node, which
 * then owns it. It's as large as Qt measures it; a layout changes that.
 *
 * `createInfo` points to a valid `MimiQtViewCreateInfoROP`; `view` is
 * valid for a write.
 */
MIMI_API MimiResult
mimiCreateQtViewROP(MimiInstance instance,
                    const MimiQtViewCreateInfoROP* createInfo, MimiNode* view);

/**
 * Makes a QML item from `qml`, mitsuami's imports in front
 * (`"QQC2.SpinBox { to: 5 }"`), for `pfnCreate` to return: `*item` is its
 * `QObject *`. QML that doesn't load is `MIMI_ERROR_VALIDATION_FAILURE`,
 * the messenger saying why.
 *
 * `qml` is a NUL-terminated string; `item` is valid for a write.
 */
MIMI_API MimiResult mimiLoadQmlROP(MimiInstance instance, const char* qml,
                                   void** item);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_QT_NATIVE_H */
