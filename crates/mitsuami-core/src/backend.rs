//! The contract every platform backend implements.

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;

use crate::a11y::{A11yAction, ActionError};
use crate::app_info::{AppInfo, NativeAppInfo};
use crate::command::{Command, UiEvent};
use crate::geometry::{Insets, Point, Size};
use crate::widget::NodeId;

pub use mitsuami_model::backend::*;

/// How backends report native events. Events are queued; the [`Ui`](crate::Ui)
/// drains them when the backend calls [`Core::process_events`](crate::Core::process_events)
/// (or right after a [`Backend::perform`]).
#[derive(Clone, Default)]
pub struct EventSink {
    queue: Rc<RefCell<VecDeque<(NodeId, UiEvent)>>>,
}

impl EventSink {
    pub fn emit(&self, id: NodeId, event: UiEvent) {
        self.queue.borrow_mut().push_back((id, event));
    }

    pub(crate) fn pop(&self) -> Option<(NodeId, UiEvent)> {
        self.queue.borrow_mut().pop_front()
    }

    pub fn is_empty(&self) -> bool {
        self.queue.borrow().is_empty()
    }
}

/// What the test harness (`mitsuami-test`) needs from a backend beyond the
/// [`Backend`] contract. Implemented by each backend's shareable handle.
pub trait TestHooks {
    /// Short name used in snapshot and visual baseline paths: `"appkit"`,
    /// `"gtk"`, `"winui"`, `"kirigami"`.
    fn name(&self) -> &'static str;
    /// Resizes a window's content area the way the user would, so the
    /// platform reports it back as `WindowResized`.
    fn resize_window(&self, window: NodeId, size: Size);
    /// Clicks the window's close button, the way the user would, so the
    /// platform reports `WindowCloseRequested`. Whether it closes is the
    /// app's call.
    fn close_window(&self, window: NodeId);
    /// Commands applied since the last call (record them when asked to).
    fn take_command_log(&self) -> Vec<Command>;
    /// Live native nodes, as a leak detector.
    fn node_count(&self) -> usize;
    /// What this window shows of the app's id, name and icon (see
    /// [`AppInfo`]), read from the platform.
    fn app_info(&self, window: NodeId) -> NativeAppInfo;
    /// The files dragging this row out of its `List` or `Table` carries
    /// (`Prop::RowFiles`), as the platform's drag source gives them: the
    /// selected rows' when the row is selected, else its own. `node` is the
    /// row's host (a table's: any of its cells'). `None` if it doesn't drag.
    /// Nothing here can start a real drag; this goes through the backend's
    /// own drag handling up to where the platform takes the files.
    fn dragged_files(&self, node: NodeId) -> Option<Vec<std::path::PathBuf>>;
    /// The node a click at `at`, in a window's content, reaches as the
    /// platform hit-tests it: the topmost there, past containers clicks
    /// pass through (`Prop::ClickThrough`). `None` if it reaches none;
    /// `Unsupported` where the backend can't tell yet.
    fn hit(&self, _window: NodeId, _at: Point) -> Result<Option<NodeId>, ActionError> {
        Err(ActionError::Unsupported)
    }
    /// Called after every settle: lets the platform catch up on work it
    /// does asynchronously (showing windows, allocating, delivering queued
    /// notifications) without waiting. Every backend has some: AppKit lays
    /// out tables and toolbars, which make their views in a layout pass.
    fn settle(&self) {}
}

pub trait Backend {
    /// Called once when the backend is attached to a [`Ui`](crate::Ui).
    fn init(&mut self, events: EventSink);

    fn metrics(&self) -> PlatformMetrics;

    /// The toolkit it shows views with, where it isn't the target's own
    /// (`Toolkit::of_target`): Kirigami's, on Linux.
    fn toolkit(&self) -> Option<crate::backend::Toolkit> {
        None
    }

    /// Where this `Group` puts its content, if not where the metrics'
    /// `group_insets` or `titled_group_insets` say: a tweak can move its
    /// heading or change its border. Asked when the group is measured.
    fn group_insets(&self, _id: NodeId) -> Option<Insets> {
        None
    }

    /// Where this `Tabs` puts its pages, if not where the metrics'
    /// `tab_insets` say: its style can give it another strip. Asked when
    /// its strip is measured.
    fn tab_insets(&self, _id: NodeId) -> Option<Insets> {
        None
    }

    /// Where this `ScrollView`'s viewport would be in its frame with every
    /// scroll bar it may show shown (on the axes it scrolls, unless its
    /// `ScrollBars` are off): the room classic bars take, none where they
    /// overlay, and a frame's. Its natural size counts that room whether
    /// the bars show or not, as GTK's scrolled window measures, so bars
    /// coming and going (`ViewportInsets`) don't resize it. Asked when it's
    /// laid out.
    fn scroll_bar_room(&self, _id: NodeId) -> Insets {
        Insets::ZERO
    }

    /// Applies a batch of commands to the native tree.
    fn apply(&mut self, batch: &[Command]);

    /// Intrinsic size of a leaf widget. Called synchronously during layout,
    /// after all commands of the current batch have been applied.
    fn measure(&mut self, id: NodeId, request: MeasureRequest) -> Size;

    /// Performs an accessibility action on the native control, as assistive
    /// technology would. Resulting events go through the [`EventSink`].
    fn perform(&mut self, id: NodeId, action: &A11yAction) -> Result<(), ActionError>;

    /// Synthesizes raw user input on a native control, as close to real input
    /// as the platform allows. Used by end-to-end tests.
    fn synthesize(&mut self, id: NodeId, input: &SyntheticInput) -> Result<(), ActionError>;

    fn native_state(&self, id: NodeId) -> Option<NativeState>;

    /// Whether the platform shows a node: `false` for one in a part of its
    /// window it folds away or hides (a narrow window's sidebar on
    /// Kirigami, a page not shown), or in a window not shown. What it
    /// refuses there is reported as `NotShown`. `None` where it can't tell.
    fn shown(&self, _id: NodeId) -> Option<bool> {
        None
    }

    /// The work area of a window's screen (the screen less its bars and
    /// docks), as the content size of a window filling it, in points; with
    /// `None`, of the screen a new window opens on. `None` if the platform
    /// can't tell (no screen).
    fn work_area(&self, window: Option<NodeId>) -> Option<Size>;

    /// Offscreen screenshot of a window or node. Async because some
    /// platforms render asynchronously (WinUI's `RenderTargetBitmap`);
    /// reply whenever it's ready, right away if possible.
    fn capture(&mut self, id: NodeId, reply: crate::services::Reply<Result<Image, CaptureError>>);

    /// The platform's clipboard, dialogs and menus. Called once, when the
    /// backend is attached; tests may replace the result.
    fn services(&self) -> Box<dyn crate::services::Services>;

    /// The app's id, name and icon, set before the app's first window, and
    /// perhaps again later (tests). Apply what the platform has a place
    /// for, to the windows there are and those to come.
    fn set_app_info(&mut self, info: &AppInfo);

    /// The user's languages, and how the user's region writes numbers
    /// and dates. Called once, when the backend is attached.
    fn locale(&self) -> std::rc::Rc<dyn crate::l10n::PlatformLocale>;

    /// The app's language, which the core chose from the user's, and
    /// whether it's written right to left: set before the app's first
    /// window, and again when the app changes it. Make the toolkit's own
    /// chrome follow it where the platform lets an app choose (the
    /// direction of title bars, menus and dialogs). Native widgets get
    /// their direction as `Prop::LayoutDirection`.
    fn set_locale(&mut self, language: &crate::l10n::LanguageIdentifier, right_to_left: bool);
}
