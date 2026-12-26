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
#define MIMI_ROP_testing_SPEC_VERSION 5
#define MIMI_ROP_TESTING_EXTENSION_NAME "MIMI_ROP_testing"

#define MIMI_TYPE_NODE_QUERY_ROP ((MimiStructureType)1000011001)
#define MIMI_TYPE_A11Y_STATE_ROP ((MimiStructureType)1000011002)
#define MIMI_TYPE_SCRIPTED_REQUEST_INFO_ROP ((MimiStructureType)1000011003)
#define MIMI_TYPE_SCRIPTED_NOTIFICATION_ROP ((MimiStructureType)1000011004)
#define MIMI_TYPE_SCRIPTED_MENU_ITEM_ROP ((MimiStructureType)1000011005)
#define MIMI_TYPE_SCRIPTED_TRAY_ROP ((MimiStructureType)1000011006)

/**
 * A request the app made of the scripted services that the test took
 * (`mimiTakeScriptedRequestROP`), until it answers it: 0 is none.
 */
typedef uint64_t MimiScriptedRequestROP;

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
   * A radio group's options, a sidebar's items and document tabs aren't
   * nodes: a query by role and text (`MIMI_A11Y_ROLE_RADIO_BUTTON`,
   * `…_LIST_ITEM`, `…_TAB`) finds their group, sidebar or strip, which this
   * chooses one on by its text, as the Rust test kit's `click` does.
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
   * Choose the item with id `index` of the node's context menu, without the
   * menu opening. On a sidebar, its own (`MIMI_MENU_TARGET_CONTEXT_MENU`):
   * Kirigami's sidebar shows none, as KDE's mostly don't, and refuses it
   * (`FEATURE_UNSUPPORTED`), as a platform ignores a property it has no
   * place for.
   * A menu built as it opens (`MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU`, and
   * `…_BUTTON_MENU` for `MENU_ITEM_ROP`) is built first, as the user's
   * opening builds it: the app hears `MENU_OPENING` during the call.
   */
  MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP = 1000011412,
  /**
   * Choose the item with id `index` of a menu button's or split button's
   * menu (`MIMI_MENU_TARGET_BUTTON_MENU`), without the menu opening.
   */
  MIMI_A11Y_ACTION_MENU_ITEM_ROP = 1000011413,
  /**
   * Choose a search field's suggestion `index`.
   */
  MIMI_A11Y_ACTION_CHOOSE_SUGGESTION_ROP = 1000011414,
  /**
   * Choose the item with id `index` in one of a sidebar's items' menus
   * (`MIMI_MENU_TARGET_SIDEBAR_ITEM`; ids are unique across its items), on
   * the sidebar, without the menu opening. Version 3.
   */
  MIMI_A11Y_ACTION_SIDEBAR_ITEM_MENU_ITEM_ROP = 1000011415,
  /**
   * Add a list's, table's or tree's row to the selection, keeping the rows
   * selected, as assistive technology does and a Ctrl or Cmd click does
   * (`SELECT_ROP` replaces it). Only in a multiple-selection list:
   * `FEATURE_UNSUPPORTED` in the others. Version 4.
   */
  MIMI_A11Y_ACTION_ADD_TO_SELECTION_ROP = 1000011416
};

/**
 * How `MimiNodeQueryROP` finds nodes, as the Rust test kit's queries do:
 * by what users and assistive technology perceive.
 */
typedef int32_t MimiNodeQueryKindROP;
enum {
  /**
   * A role (`role`), and, unless `text` is NULL, the exact name.
   */
  MIMI_NODE_QUERY_KIND_ROLE_ROP = 1000011421,
  /**
   * Visible text (`text`): a text, a heading, or a control's caption.
   */
  MIMI_NODE_QUERY_KIND_TEXT_ROP = 1000011422,
  /**
   * The name assistive technology reads (`text`), of anything but a text:
   * for form fields.
   */
  MIMI_NODE_QUERY_KIND_LABEL_ROP = 1000011423,
  /**
   * The last resort: a test id the app set (`text`).
   */
  MIMI_NODE_QUERY_KIND_TEST_ID_ROP = 1000011424
};

/**
 * Which of a node's texts `mimiGetA11yTextROP` reads.
 */
typedef int32_t MimiA11yTextROP;
enum {
  /**
   * Its name: a button's label, a field's accessible label, a text's text.
   */
  MIMI_A11Y_TEXT_NAME_ROP = 1000011431,
  /**
   * Its description: a tooltip, a field's error.
   */
  MIMI_A11Y_TEXT_DESCRIPTION_ROP = 1000011432,
  /**
   * Its value: a field's text, a slider's number, a choice's option.
   */
  MIMI_A11Y_TEXT_VALUE_ROP = 1000011433
};

/**
 * Where files dragged from the file manager are, for `mimiDragFilesROP`.
 */
typedef int32_t MimiFileDragROP;
enum {
  /**
   * They come over the node.
   */
  MIMI_FILE_DRAG_ENTER_ROP = 1000011441,
  /**
   * They leave it without being dropped.
   */
  MIMI_FILE_DRAG_LEAVE_ROP = 1000011442,
  /**
   * They're dropped on it, having come over it first, as a real drop.
   */
  MIMI_FILE_DRAG_DROP_ROP = 1000011443
};

/**
 * What a scripted request asks for.
 */
typedef int32_t MimiScriptedRequestKindROP;
enum {
  /**
   * An alert (`mimiShowAlert`): answered with the button chosen.
   */
  MIMI_SCRIPTED_REQUEST_KIND_ALERT_ROP = 1000011451,
  /**
   * An open dialog: answered with the paths chosen, or none.
   */
  MIMI_SCRIPTED_REQUEST_KIND_OPEN_FILE_ROP = 1000011452,
  /**
   * A save dialog: answered with the path chosen, or none.
   */
  MIMI_SCRIPTED_REQUEST_KIND_SAVE_FILE_ROP = 1000011453,
  /**
   * Items to move to the trash. Nothing has been moved: the test does what
   * it wants the platform to have done, then answers.
   */
  MIMI_SCRIPTED_REQUEST_KIND_TRASH_ROP = 1000011454,
  /**
   * A file, folder or URL to open in another app.
   */
  MIMI_SCRIPTED_REQUEST_KIND_LAUNCH_ROP = 1000011455
};

typedef MimiFlags64 MimiA11yStateFlagsROP;
/**
 * It's in what assistive technology reads: shown, not hidden. Without it,
 * the rest is empty.
 */
#define MIMI_A11Y_STATE_SHOWN_BIT_ROP ((MimiA11yStateFlagsROP)0x1)
#define MIMI_A11Y_STATE_ENABLED_BIT_ROP ((MimiA11yStateFlagsROP)0x2)
/**
 * It has the keyboard focus, as the platform says.
 */
#define MIMI_A11Y_STATE_FOCUSED_BIT_ROP ((MimiA11yStateFlagsROP)0x4)
/**
 * It checks (a checkbox, a switch, a toggle button): `CHECKED` says how.
 */
#define MIMI_A11Y_STATE_CHECKABLE_BIT_ROP ((MimiA11yStateFlagsROP)0x8)
#define MIMI_A11Y_STATE_CHECKED_BIT_ROP ((MimiA11yStateFlagsROP)0x10)
/**
 * A checkbox in the mixed state, whatever `CHECKED` says.
 */
#define MIMI_A11Y_STATE_MIXED_BIT_ROP ((MimiA11yStateFlagsROP)0x20)
/**
 * A row, which `SELECTED` says is selected or not.
 */
#define MIMI_A11Y_STATE_SELECTABLE_BIT_ROP ((MimiA11yStateFlagsROP)0x40)
#define MIMI_A11Y_STATE_SELECTED_BIT_ROP ((MimiA11yStateFlagsROP)0x80)
/**
 * A tree's item that opens, which `EXPANDED` says is open or not.
 */
#define MIMI_A11Y_STATE_EXPANDABLE_BIT_ROP ((MimiA11yStateFlagsROP)0x100)
#define MIMI_A11Y_STATE_EXPANDED_BIT_ROP ((MimiA11yStateFlagsROP)0x200)
/**
 * A text field shown but not editable.
 */
#define MIMI_A11Y_STATE_READ_ONLY_BIT_ROP ((MimiA11yStateFlagsROP)0x400)
/**
 * A text field that hides its text, which isn't its value.
 */
#define MIMI_A11Y_STATE_PASSWORD_BIT_ROP ((MimiA11yStateFlagsROP)0x800)
/**
 * A text field with an error, which is its description.
 */
#define MIMI_A11Y_STATE_INVALID_BIT_ROP ((MimiA11yStateFlagsROP)0x1000)
/**
 * A tree's item whose children are being read.
 */
#define MIMI_A11Y_STATE_BUSY_BIT_ROP ((MimiA11yStateFlagsROP)0x2000)

typedef MimiFlags64 MimiScriptedRequestFlagsROP;
/**
 * An open dialog that takes several items.
 */
#define MIMI_SCRIPTED_REQUEST_MULTIPLE_BIT_ROP \
  ((MimiScriptedRequestFlagsROP)0x1)
/**
 * An open dialog that chooses folders, not files.
 */
#define MIMI_SCRIPTED_REQUEST_DIRECTORIES_BIT_ROP \
  ((MimiScriptedRequestFlagsROP)0x2)

typedef MimiFlags64 MimiScriptedMenuItemFlagsROP;
#define MIMI_SCRIPTED_MENU_ITEM_ENABLED_BIT_ROP \
  ((MimiScriptedMenuItemFlagsROP)0x1)
/**
 * It shows a check mark, alone or as one of a group of radio items:
 * `CHECKED` says if it's checked.
 */
#define MIMI_SCRIPTED_MENU_ITEM_CHECKABLE_BIT_ROP \
  ((MimiScriptedMenuItemFlagsROP)0x2)
#define MIMI_SCRIPTED_MENU_ITEM_CHECKED_BIT_ROP \
  ((MimiScriptedMenuItemFlagsROP)0x4)
/**
 * One of a group of radio items.
 */
#define MIMI_SCRIPTED_MENU_ITEM_RADIO_BIT_ROP \
  ((MimiScriptedMenuItemFlagsROP)0x8)

typedef MimiFlags64 MimiScriptedTrayFlagsROP;
/**
 * The app shows a tray icon.
 */
#define MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP ((MimiScriptedTrayFlagsROP)0x1)

typedef struct MimiNodeQueryROP MimiNodeQueryROP;
typedef struct MimiA11yStateROP MimiA11yStateROP;
typedef struct MimiScriptedRequestInfoROP MimiScriptedRequestInfoROP;
typedef struct MimiScriptedMenuItemROP MimiScriptedMenuItemROP;
typedef struct MimiScriptedNotificationROP MimiScriptedNotificationROP;
typedef struct MimiScriptedTrayROP MimiScriptedTrayROP;

/**
 * What `mimiQueryNodesROP` looks for.
 */
struct MimiNodeQueryROP {
  MimiStructureType type;
  const void* next;
  MimiNodeQueryKindROP kind;
  /**
   * For `MIMI_NODE_QUERY_KIND_ROLE_ROP`; else ignored.
   */
  MimiA11yRole role;
  /**
   * The text, name or test id; NULL for a role's any name.
   */
  const char* text;
};

/**
 * What assistive technology reads of a node, but its text
 * (`mimiGetA11yTextROP`).
 */
struct MimiA11yStateROP {
  MimiStructureType type;
  void* next;
  MimiA11yStateFlagsROP flags;
  /**
   * What it reads out as; `MIMI_A11Y_ROLE_NONE` when not shown.
   */
  MimiA11yRole role;
  /**
   * A tree's item: how deep, 1 at the top; else 0.
   */
  uint32_t level;
  /**
   * Where it is, in its window's coordinates.
   */
  MimiRect2Df frame;
};

/**
 * What a scripted request asks, as the app asked it. Its texts and arrays
 * live until the request is answered or the instance ends.
 */
struct MimiScriptedRequestInfoROP {
  MimiStructureType type;
  void* next;
  MimiScriptedRequestKindROP kind;
  MimiScriptedRequestFlagsROP flags;
  /**
   * The window it shows on; `MIMI_NULL_HANDLE`: none named.
   */
  MimiNode window;
  /**
   * An alert's or a dialog's title; NULL: none.
   */
  const char* title;
  /**
   * An alert's message; NULL: none.
   */
  const char* message;
  /**
   * An alert's style.
   */
  MimiAlertStyle style;
  uint32_t buttonCount;
  /**
   * An alert's buttons, as it shows them (its default one when it gave
   * none), first the default.
   */
  const char* const* buttons;
  /**
   * An alert's destructive button's index; -1: none.
   */
  int32_t destructiveButton;
  uint32_t filterCount;
  /**
   * A dialog's filters.
   */
  const MimiFileFilter* filters;
  /**
   * A save dialog's suggested name; NULL: none.
   */
  const char* defaultName;
  /**
   * The folder a dialog opens in; NULL: the platform's choice.
   */
  const char* startFolder;
  uint32_t pathCount;
  /**
   * A trash's items, or the one path a launch opens.
   */
  const char* const* paths;
  /**
   * The URL a launch opens; NULL: it opens a path.
   */
  const char* url;
};

/**
 * A menu bar's or the tray's item, as the scripted services hold it. Its
 * title lives until the next `mimiGetScriptedMenuItemROP`.
 */
struct MimiScriptedMenuItemROP {
  MimiStructureType type;
  void* next;
  MimiScriptedMenuItemFlagsROP flags;
  const char* title;
};

/**
 * A notification showing. Its texts live until the next
 * `mimiEnumerateScriptedNotificationsROP`.
 */
struct MimiScriptedNotificationROP {
  MimiStructureType type;
  void* next;
  /**
   * What names it: the app's, or the one the core gave it.
   */
  const char* id;
  const char* title;
  /**
   * NULL: none.
   */
  const char* body;
};

/**
 * The tray icon the app shows, as the scripted services hold it. Its texts
 * live until the next `mimiGetScriptedTrayROP`; NULL with none.
 */
struct MimiScriptedTrayROP {
  MimiStructureType type;
  void* next;
  MimiScriptedTrayFlagsROP flags;
  const char* title;
  /**
   * Empty: none.
   */
  const char* tooltip;
};

typedef MimiResult (*PFN_mimiFindNodeByA11yLabelROP)(MimiNode window,
                                                     const char* label,
                                                     MimiNode* node);
typedef MimiResult (*PFN_mimiPerformA11yActionROP)(MimiNode node,
                                                   MimiA11yActionROP action,
                                                   uint32_t index,
                                                   const char* value);
typedef MimiResult (*PFN_mimiRequestWindowCloseROP)(MimiNode window);
typedef MimiResult (*PFN_mimiQueryNodesROP)(MimiNode window,
                                            const MimiNodeQueryROP* query,
                                            uint32_t nodeCapacityInput,
                                            uint32_t* nodeCountOutput,
                                            MimiNode* nodes);
typedef MimiResult (*PFN_mimiGetA11yStateROP)(MimiNode node,
                                              MimiA11yStateROP* state);
typedef MimiResult (*PFN_mimiGetA11yTextROP)(MimiNode node,
                                             MimiA11yTextROP which,
                                             uint32_t textCapacityInput,
                                             uint32_t* textCountOutput,
                                             char* text);
typedef MimiResult (*PFN_mimiPressKeyROP)(MimiNode node,
                                          const MimiShortcut* key);
typedef MimiResult (*PFN_mimiTypeTextROP)(MimiNode node, const char* text);
typedef MimiResult (*PFN_mimiScrollByROP)(MimiNode node, float dx, float dy);
typedef MimiResult (*PFN_mimiSetPointerOverROP)(MimiNode node, MimiBool32 over);
typedef MimiResult (*PFN_mimiClickAtROP)(MimiNode node, float x, float y);
typedef MimiResult (*PFN_mimiClickROP)(MimiNode node);
typedef MimiResult (*PFN_mimiDoubleClickROP)(MimiNode node);
typedef MimiResult (*PFN_mimiDragFilesROP)(MimiNode node, MimiFileDragROP drag,
                                           uint32_t pathCount,
                                           const char* const* paths);
typedef MimiResult (*PFN_mimiMoveRowsROP)(MimiNode node, uint32_t rowCount,
                                          const MimiRowKey* rows,
                                          MimiRowDrop drop,
                                          MimiRowKey targetRow);
typedef MimiResult (*PFN_mimiEnumerateWindowsROP)(MimiInstance instance,
                                                  uint32_t windowCapacityInput,
                                                  uint32_t* windowCountOutput,
                                                  MimiNode* windows);
typedef MimiResult (*PFN_mimiUseScriptedServicesROP)(MimiInstance instance);
typedef MimiResult (*PFN_mimiGetScriptedRequestCountROP)(MimiInstance instance,
                                                         uint32_t* count);
typedef MimiResult (*PFN_mimiTakeScriptedRequestROP)(
    MimiInstance instance, MimiScriptedRequestKindROP kind,
    MimiScriptedRequestROP* request);
typedef MimiResult (*PFN_mimiGetScriptedRequestInfoROP)(
    MimiInstance instance, MimiScriptedRequestROP request,
    MimiScriptedRequestInfoROP* info);
typedef MimiResult (*PFN_mimiAnswerAlertROP)(MimiInstance instance,
                                             MimiScriptedRequestROP request,
                                             uint32_t button);
typedef MimiResult (*PFN_mimiAnswerOpenFileROP)(MimiInstance instance,
                                                MimiScriptedRequestROP request,
                                                uint32_t pathCount,
                                                const char* const* paths);
typedef MimiResult (*PFN_mimiAnswerSaveFileROP)(MimiInstance instance,
                                                MimiScriptedRequestROP request,
                                                const char* path);
typedef MimiResult (*PFN_mimiAnswerScriptedRequestROP)(
    MimiInstance instance, MimiScriptedRequestROP request,
    MimiRequestOutcome outcome, const char* message);
typedef MimiResult (*PFN_mimiGetScriptedClipboardTextROP)(
    MimiInstance instance, MimiBool32* hasText, uint32_t textCapacityInput,
    uint32_t* textCountOutput, char* text);
typedef MimiResult (*PFN_mimiSetScriptedClipboardTextROP)(MimiInstance instance,
                                                          const char* text);
typedef MimiResult (*PFN_mimiEnumerateScriptedNotificationsROP)(
    MimiInstance instance, uint32_t notificationCapacityInput,
    uint32_t* notificationCountOutput,
    MimiScriptedNotificationROP* notifications);
typedef MimiResult (*PFN_mimiClickScriptedNotificationROP)(
    MimiInstance instance, const char* id);
typedef MimiResult (*PFN_mimiSetScriptedNotificationOutcomeROP)(
    MimiInstance instance, MimiRequestOutcome outcome);
typedef MimiResult (*PFN_mimiChooseMenuItemROP)(MimiInstance instance,
                                                MimiMenuTarget target,
                                                uint32_t item);
typedef MimiResult (*PFN_mimiGetScriptedMenuItemROP)(
    MimiInstance instance, MimiMenuTarget target, uint32_t item,
    MimiScriptedMenuItemROP* state);
typedef MimiResult (*PFN_mimiGetScriptedTrayROP)(MimiInstance instance,
                                                 MimiScriptedTrayROP* tray);
typedef MimiResult (*PFN_mimiSetScriptedTrayHostROP)(MimiInstance instance,
                                                     MimiBool32 running);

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
 * NULL. Its events come during the call. A node that isn't shown is
 * `CALL_ORDER_INVALID`, as a disabled one is: one hidden (its style, a
 * tab view's page not chosen, or round it), which neither the user nor
 * assistive technology reaches, or one the platform folds away (a
 * sidebar in a narrow window) and so refuses.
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

/**
 * The nodes in `window` that `query` finds, in reading order, by the
 * two-call idiom: as the Rust test kit's `get_by_role`, `get_by_text`,
 * `get_by_label` and `get_by_test_id` find them.
 *
 * `query` points to a `MimiNodeQueryROP`; `nodeCountOutput` is valid for a
 * write; `nodes` holds `nodeCapacityInput` handles.
 */
MIMI_API MimiResult mimiQueryNodesROP(MimiNode window,
                                      const MimiNodeQueryROP* query,
                                      uint32_t nodeCapacityInput,
                                      uint32_t* nodeCountOutput,
                                      MimiNode* nodes);

/**
 * What assistive technology reads of a node, its text aside: its role,
 * whether it's shown, enabled, focused, checked, selected, open, and
 * where. A node it doesn't read (hidden, or on a page not shown) has
 * only its focus.
 *
 * `state` points to a `MimiA11yStateROP`, its `type` set.
 */
MIMI_API MimiResult mimiGetA11yStateROP(MimiNode node, MimiA11yStateROP* state);

/**
 * One of a node's texts, as assistive technology reads it, by the
 * two-call idiom: empty when it has none, or isn't shown.
 *
 * `textCountOutput` is valid for a write; `text` holds
 * `textCapacityInput` bytes.
 */
MIMI_API MimiResult mimiGetA11yTextROP(MimiNode node, MimiA11yTextROP which,
                                       uint32_t textCapacityInput,
                                       uint32_t* textCountOutput, char* text);

/**
 * Presses a key and releases it on a node, with the modifiers `key`
 * holds, as the keyboard does: focused on the node, where it takes focus,
 * else on the window's focus. Shortcuts take it first (the nodes' keys,
 * `mimiSetKeys`, and the menus'), then the focused control; a key nothing
 * takes is `FEATURE_UNSUPPORTED`. A node that isn't shown is
 * `CALL_ORDER_INVALID`, as a disabled one is: hidden (its style, a tab
 * view's page not chosen, or round it), or folded away by the platform
 * (a sidebar in a narrow window). A text field takes its editing keys
 * (Ctrl+A), and passes the others on, as a user's do.
 *
 * `key` points to a `MimiShortcut`.
 */
MIMI_API MimiResult mimiPressKeyROP(MimiNode node, const MimiShortcut* key);

/**
 * Types `text` into a node a key at a time, as the keyboard does: each
 * character a key pressed, where the caret is. Where a text the app set
 * leaves the caret is the platform's (GTK's at its end, Qt's at its
 * start), as it is for a user: `MIMI_A11Y_ACTION_SET_VALUE_ROP` replaces
 * the whole text instead.
 *
 * `text` is a NUL-terminated string.
 */
MIMI_API MimiResult mimiTypeTextROP(MimiNode node, const char* text);

/**
 * Scrolls a scroll view, list, table or tree as the wheel or trackpad
 * does, by `dx` and `dy` points (positive: towards the content's end).
 */
MIMI_API MimiResult mimiScrollByROP(MimiNode node, float dx, float dy);

/**
 * The pointer comes over a node that reports hover, or leaves it,
 * through the platform's own hover handling. A real pointer over a node
 * is over those around it too: send each, outermost first as it comes
 * in, innermost first as it leaves.
 */
MIMI_API MimiResult mimiSetPointerOverROP(MimiNode node, MimiBool32 over);

/**
 * Clicks the primary button at a point in a drawn node, in its own
 * coordinates: where pointer handling is the app's. Other controls take
 * `MIMI_A11Y_ACTION_ACTIVATE_ROP`.
 */
MIMI_API MimiResult mimiClickAtROP(MimiNode node, float x, float y);

/**
 * Clicks a box that hears clicks (`MIMI_BOOL_PROPERTY_CLICKABLE`), through
 * the platform's own handling, as a mouse does: it isn't a control
 * assistive technology presses. Those take `MIMI_A11Y_ACTION_ACTIVATE_ROP`,
 * and a drawn node `mimiClickAtROP`. Version 5.
 */
MIMI_API MimiResult mimiClickROP(MimiNode node);

/**
 * Double-clicks a node that reports double clicks, through the
 * platform's own handling.
 */
MIMI_API MimiResult mimiDoubleClickROP(MimiNode node);

/**
 * Files dragged from the file manager come over a node that takes them
 * (`mimiSetFileDrop`), leave it, or are dropped on it, through the
 * platform's own drag handling. `paths` (`pathCount` of them) are ignored
 * as they leave.
 *
 * `paths` holds `pathCount` NUL-terminated paths.
 */
MIMI_API MimiResult mimiDragFilesROP(MimiNode node, MimiFileDragROP drag,
                                     uint32_t pathCount,
                                     const char* const* paths);

/**
 * Drags rows of a list or tree that moves them (`MimiRowMoveFlags`;
 * tables don't move rows) within it and drops them onto a row, before one,
 * or at the end (`targetRow` ignored), through its own drop handling: the
 * app hears `MIMI_TYPE_EVENT_DATA_ROWS_MOVED` where the platform takes
 * the drop. Nothing starts a real drag.
 *
 * `rows` holds `rowCount` keys.
 */
MIMI_API MimiResult mimiMoveRowsROP(MimiNode node, uint32_t rowCount,
                                    const MimiRowKey* rows, MimiRowDrop drop,
                                    MimiRowKey targetRow);

/**
 * Every open window, oldest first, by the two-call idiom: the app's own,
 * and those it opened itself (a dialog, an About window). The Rust test
 * kit's `window_titled` finds one among them by its title
 * (`mimiGetA11yTextROP`'s name).
 *
 * `windowCountOutput` is valid for a write; `windows` holds
 * `windowCapacityInput` handles.
 */
MIMI_API MimiResult mimiEnumerateWindowsROP(MimiInstance instance,
                                            uint32_t windowCapacityInput,
                                            uint32_t* windowCountOutput,
                                            MimiNode* windows);

/**
 * Gives the instance the Rust test kit's scripted platform services from
 * its start: no real dialog, clipboard, notification, trash, launch, app
 * menu or tray. What the app asks of them waits for the test's answer
 * (`mimiTakeScriptedRequestROP`), as every Rust test's do. Call it before
 * `INSTANCE_READY` (before `mimiRunInstance`, or an embedded instance's
 * first turn): the app's first calls already reach them.
 */
MIMI_API MimiResult mimiUseScriptedServicesROP(MimiInstance instance);

/**
 * How many requests wait to be taken, of any kind.
 *
 * `count` is valid for a write.
 */
MIMI_API MimiResult mimiGetScriptedRequestCountROP(MimiInstance instance,
                                                   uint32_t* count);

/**
 * Takes the oldest request of `kind` still waiting: `*request` is it, or 0
 * when none is. It waits for the test's answer (`mimiAnswerAlertROP` and
 * the others); one never answered is cancelled as the instance ends.
 *
 * `request` is valid for a write.
 */
MIMI_API MimiResult mimiTakeScriptedRequestROP(MimiInstance instance,
                                               MimiScriptedRequestKindROP kind,
                                               MimiScriptedRequestROP* request);

/**
 * What a request the test took asks, as the app asked it.
 *
 * `info` points to a `MimiScriptedRequestInfoROP`, valid for a write.
 */
MIMI_API MimiResult mimiGetScriptedRequestInfoROP(
    MimiInstance instance, MimiScriptedRequestROP request,
    MimiScriptedRequestInfoROP* info);

/**
 * Answers an alert as the user would: `button` is the index of the one
 * chosen, among those `mimiGetScriptedRequestInfoROP` gives.
 */
MIMI_API MimiResult mimiAnswerAlertROP(MimiInstance instance,
                                       MimiScriptedRequestROP request,
                                       uint32_t button);

/**
 * Answers an open dialog as the user would: with the `pathCount` items
 * chosen, or cancelled with none. More than one only where it takes
 * several.
 *
 * `paths` holds `pathCount` NUL-terminated paths, in the platform's own
 * encoding.
 */
MIMI_API MimiResult mimiAnswerOpenFileROP(MimiInstance instance,
                                          MimiScriptedRequestROP request,
                                          uint32_t pathCount,
                                          const char* const* paths);

/**
 * Answers a save dialog as the user would: with the path chosen, or
 * cancelled with NULL.
 *
 * `path` is NULL or a NUL-terminated path, in the platform's own encoding.
 */
MIMI_API MimiResult mimiAnswerSaveFileROP(MimiInstance instance,
                                          MimiScriptedRequestROP request,
                                          const char* path);

/**
 * Answers a trash or a launch as the platform would: done
 * (`MIMI_REQUEST_OUTCOME_COMPLETED`), the user said no, unavailable, or
 * failed with `message` saying why.
 *
 * `message` is NULL or a NUL-terminated string.
 */
MIMI_API MimiResult mimiAnswerScriptedRequestROP(MimiInstance instance,
                                                 MimiScriptedRequestROP request,
                                                 MimiRequestOutcome outcome,
                                                 const char* message);

/**
 * The scripted clipboard's text, by the two-call idiom: `*hasText` says
 * whether it holds any.
 *
 * `hasText` and `textCountOutput` are valid for a write; `text` holds
 * `textCapacityInput` bytes.
 */
MIMI_API MimiResult mimiGetScriptedClipboardTextROP(MimiInstance instance,
                                                    MimiBool32* hasText,
                                                    uint32_t textCapacityInput,
                                                    uint32_t* textCountOutput,
                                                    char* text);

/**
 * Puts text on the scripted clipboard, as another app copying it would.
 *
 * `text` is a NUL-terminated string.
 */
MIMI_API MimiResult mimiSetScriptedClipboardTextROP(MimiInstance instance,
                                                    const char* text);

/**
 * The notifications showing, oldest first, by the two-call idiom: those
 * withdrawn or clicked are gone, and one replaced by another with its id
 * is where it was, with the new text.
 *
 * `notificationCountOutput` is valid for a write; `notifications` holds
 * `notificationCapacityInput` structures.
 */
MIMI_API MimiResult mimiEnumerateScriptedNotificationsROP(
    MimiInstance instance, uint32_t notificationCapacityInput,
    uint32_t* notificationCountOutput,
    MimiScriptedNotificationROP* notifications);

/**
 * Clicks the notification with this id, as the user would: it goes from
 * those showing and the app hears it. `FEATURE_UNSUPPORTED` if none shows
 * with it.
 *
 * `id` is a NUL-terminated string.
 */
MIMI_API MimiResult mimiClickScriptedNotificationROP(MimiInstance instance,
                                                     const char* id);

/**
 * What showing a notification answers from now on: shown
 * (`MIMI_REQUEST_OUTCOME_COMPLETED`, at first), the user turned the app's
 * notifications off (`…_CANCELLED`), or there's nothing to show them
 * (`…_UNAVAILABLE`).
 */
MIMI_API MimiResult mimiSetScriptedNotificationOutcomeROP(
    MimiInstance instance, MimiRequestOutcome outcome);

/**
 * Chooses the menu bar's (`MIMI_MENU_TARGET_MENU_BAR`: the app's, or a
 * window's own) or the tray's (`…_TRAY`) item with the app's id `item`,
 * as a click or its shortcut would: the app hears it. Its other menus'
 * items have `MIMI_A11Y_ACTION_CONTEXT_MENU_ITEM_ROP` and the others.
 * `FEATURE_UNSUPPORTED` without such an item; `CALL_ORDER_INVALID` while
 * it's disabled.
 */
MIMI_API MimiResult mimiChooseMenuItemROP(MimiInstance instance,
                                          MimiMenuTarget target, uint32_t item);

/**
 * The menu bar's or the tray's item with the app's id `item`, as the app
 * set it. `FEATURE_UNSUPPORTED` without such an item.
 *
 * `state` points to a `MimiScriptedMenuItemROP`, valid for a write.
 */
MIMI_API MimiResult mimiGetScriptedMenuItemROP(MimiInstance instance,
                                               MimiMenuTarget target,
                                               uint32_t item,
                                               MimiScriptedMenuItemROP* state);

/**
 * The tray icon the app shows: `MIMI_SCRIPTED_TRAY_SHOWN_BIT_ROP` with one,
 * and its title and tooltip.
 *
 * `tray` points to a `MimiScriptedTrayROP`, valid for a write.
 */
MIMI_API MimiResult mimiGetScriptedTrayROP(MimiInstance instance,
                                           MimiScriptedTrayROP* tray);

/**
 * The tray's host goes away (`MIMI_FALSE`, as when a Linux panel quits)
 * or comes back: the app hears whether its icon shows.
 */
MIMI_API MimiResult mimiSetScriptedTrayHostROP(MimiInstance instance,
                                               MimiBool32 running);

#if defined(__cplusplus)
} /* extern "C" */
#endif

#endif /* MITSUAMI_ROP_TESTING_H */
