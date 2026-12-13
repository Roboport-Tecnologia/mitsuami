/* The MIMI_ROP_testing extension to mitsuami's C API. Generated from the
 * crate's Rust source by mitsuami-ffi-gen: don't edit. */

#ifndef MITSUAMI_ROP_TESTING_H
#define MITSUAMI_ROP_TESTING_H

#include <mitsuami/mitsuami.h>

#if defined(__cplusplus)
extern "C" {
#endif

/** The extension: enable it by this name in `MimiInstanceCreateInfo`. */
#define MIMI_ROP_testing 1
#define MIMI_ROP_testing_SPEC_VERSION 1
#define MIMI_ROP_TESTING_EXTENSION_NAME "MIMI_ROP_testing"

/**
 * What `mimiPerformA11yActionROP` does, as assistive technology does it.
 * Its values are in the extension's thousand.
 */
typedef int32_t MimiA11yActionROP;
enum {
  /**
   * Press, click or toggle: the control's own action.
   */
  MIMI_A11Y_ACTION_ACTIVATE_ROP = 1000011401,
  MIMI_A11Y_ACTION_FOCUS_ROP = 1000011402,
  /**
   * Replace a field's text, choose an option or a tab by its text, move a
   * slider or a number to a number, or set a colour (`#rrggbb`): `value`.
   */
  MIMI_A11Y_ACTION_SET_VALUE_ROP = 1000011403,
  /**
   * Step a slider or a number input up or down.
   */
  MIMI_A11Y_ACTION_INCREMENT_ROP = 1000011404,
  MIMI_A11Y_ACTION_DECREMENT_ROP = 1000011405,
  MIMI_A11Y_ACTION_SCROLL_INTO_VIEW_ROP = 1000011406,
  /**
   * Open or close a tree's row.
   */
  MIMI_A11Y_ACTION_EXPAND_ROP = 1000011407,
  MIMI_A11Y_ACTION_COLLAPSE_ROP = 1000011408,
  /**
   * Select a list's or table's row.
   */
  MIMI_A11Y_ACTION_SELECT_ROP = 1000011409,
  /**
   * Press the header of a table's column `index`.
   */
  MIMI_A11Y_ACTION_PRESS_HEADER_ROP = 1000011410,
  /**
   * Close document tab `index`.
   */
  MIMI_A11Y_ACTION_CLOSE_TAB_ROP = 1000011411,
  /**
   * Choose the item with id `index` of the node's context menu, or of a
   * menu or split button's menu, without the menu opening.
   */
  MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP = 1000011412,
  MIMI_A11Y_ACTION_MENU_ITEM_ROP = 1000011413,
  /**
   * Choose a search field's suggestion `index`.
   */
  MIMI_A11Y_ACTION_CHOOSE_SUGGESTION_ROP = 1000011414
};

typedef MimiResult (*PFN_mimiFindNodeByA11yLabelROP)(MimiNode window,
                                                     const char* label,
                                                     MimiNode* node);
typedef MimiResult (*PFN_mimiPerformA11yActionROP)(MimiNode node,
                                                   MimiA11yActionROP action,
                                                   uint32_t index,
                                                   const char* value);
typedef MimiResult (*PFN_mimiRequestWindowCloseROP)(MimiNode window);

/**
 * The first node in `window` (in reading order) that assistive technology
 * reads by `label`, as a screen reader's search finds it: `*node` is it,
 * or `MIMI_NULL_HANDLE` when none is. A control's own name: a button's
 * label, a field's accessible label, a text's text.
 *
 * `label` is a NUL-terminated string; `node` is valid for a write.
 */
MIMI_API MimiResult mimiFindNodeByA11yLabelROP(MimiNode window,
                                               const char* label,
                                               MimiNode* node);

/**
 * Acts on a node as assistive technology does, through the platform's own
 * accessibility (its click, its value set, its row selected), so the app
 * hears what the user's doing it would send. `index` and `value` are the
 * action's, where it takes one (see `MimiA11yActionROP`); else 0 and
 * NULL. Its events come during the call.
 *
 * `value` is null or a NUL-terminated string.
 */
MIMI_API MimiResult mimiPerformA11yActionROP(MimiNode node,
                                             MimiA11yActionROP action,
                                             uint32_t index, const char* value);

/**
 * Asks a window to close as its close button does: the app hears
 * `MIMI_TYPE_EVENT_DATA_WINDOW_CLOSE_REQUESTED`, and decides.
 */
MIMI_API MimiResult mimiRequestWindowCloseROP(MimiNode window);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_TESTING_H */
