//! Windows: their content host's size and states, and making them.

use std::cell::{Cell, RefCell};
use std::rc::Rc;
use std::time::{Duration, Instant};

use mitsuami_core::{Command, NodeId, Prop, SidebarSectionData, Size, UiEvent};

use crate::events::node_from_key;
use crate::ffi::QmlObject;
use crate::qml;
use crate::services::drawer_qml;

use super::{KirigamiHandle, State, Widget, WindowRoot, size_of};

/// `Qt::WindowFullScreen`.
const FULL_SCREEN: i32 = 0x4;
/// `Qt::WindowMaximized`.
const MAXIMIZED: i32 = 0x2;
/// `Qt::WindowMinimized`.
const MINIMIZED: i32 = 0x1;

/// `QWINDOWSIZE_MAX`, a window's largest side and its default maximum.
const WINDOW_SIZE_MAX: i32 = 16_777_215;

/// A size just given to a shown window, kept through a Wayland
/// compositor's message on its way with the size the window had: KWin
/// sends one as it gives a window the focus, and Qt takes that size over
/// the one asked for since. If the window goes back to exactly the size it
/// had, this one is asked for again, twice at most and within
/// [`KeptSize::FOR`], as GTK's backend does. Any other size is the
/// compositor's, and so is one of a window maximized or in full screen.
#[derive(Clone, Copy)]
pub(super) struct KeptSize {
    /// The content size asked for.
    size: Size,
    /// The window's own size as it was asked.
    before: (i32, i32),
    until: Instant,
    asks: u8,
}

impl KeptSize {
    const FOR: Duration = Duration::from_millis(500);
}

impl WindowRoot {
    pub(super) fn host_size(&self) -> Size {
        size_of(self.host)
    }

    /// The toolbar's height. Kirigami lays out its page stack when it
    /// polishes, before a frame, so the window's items are polished first.
    /// Against the height they're laid out at, not the window's, which is
    /// ahead of them until its resize event: a window sized twice before it
    /// showed (opened at a frame, say) had no toolbar by the second, showed
    /// that much too short, and KWin put it back there once corrected.
    fn header(&self) -> f64 {
        if let Some(header) = self.header.get() {
            return header;
        }
        self.window.polish_items();
        let header = self.window.real("mitsuamiLaidOutHeight") - self.host.real("height");
        header.max(0.0)
    }

    /// How much wider the window is than its content: by the sidebar's
    /// column, where the page row shows it beside the content. Polishing
    /// draws a frame, so only until the window has drawn its own (from
    /// then on its frames lay the row out), or when the sidebar came or
    /// was shown since: it's sized in the same commit, before a frame.
    fn side(&self) -> f64 {
        if self.sidebar.get().is_none() {
            return 0.0;
        }
        if self.sidebar_moved.replace(false) | !self.has_rendered() {
            self.window.polish_items();
        }
        self.window.real("mitsuamiSidebarWidth").max(0.0)
    }

    /// Sizes the window so its content area is `size`. Qt sizes windows in
    /// whole pixels.
    pub(super) fn place(&self, size: Size) {
        let header = self.header();
        let height = (size.height as f64 + header).round();
        let width = (size.width as f64 + self.side()).round();
        self.keep(size, (width as i32, height as i32));
        // A locked height moves with it, and a fixed size: let go first,
        // so neither bound is past the other on the way.
        if !self.resizable.get() {
            self.window.set_int("minimumWidth", 0);
            self.window.set_int("maximumWidth", WINDOW_SIZE_MAX);
            self.window.set_int("maximumWidth", width as i32);
            self.window.set_int("minimumWidth", width as i32);
        }
        if self.height_locked.get() || !self.resizable.get() {
            self.window.set_int("minimumHeight", 0);
            self.window.set_int("maximumHeight", WINDOW_SIZE_MAX);
            self.window.set_int("maximumHeight", height as i32);
            self.window.set_int("minimumHeight", height as i32);
        }
        self.window.set_real("width", width);
        self.window.set_real("height", height);
    }

    fn window_size(&self) -> (i32, i32) {
        (self.window.int("width"), self.window.int("height"))
    }

    /// Keeps `size`, for which the window is to be `window` large, in place
    /// of one given before.
    fn keep(&self, size: Size, window: (i32, i32)) {
        let before = self.window_size();
        if before == window {
            // Nothing to undo, but for the same size asked for already.
            self.kept.set(self.kept.get().filter(|kept| kept.size == size));
        } else if self.shown() && crate::ffi::wayland_display().is_some() {
            self.kept.set(Some(KeptSize { size, before, until: Instant::now() + KeptSize::FOR, asks: 2 }));
        }
    }

    /// The kept size, if the window went back to the one it had before.
    fn undone(&self) -> Option<KeptSize> {
        self.kept.get().filter(|kept| {
            self.window_size() == kept.before
                && Instant::now() < kept.until
                && self.window.window_states() & (MAXIMIZED | FULL_SCREEN | MINIMIZED) == 0
        })
    }

    /// Whether a compositor's message undid the size it was given, which is
    /// asked for again then: the size it's back to isn't reported.
    fn put_back(&self) -> bool {
        let Some(kept) = self.undone() else { return false };
        if kept.asks == 0 {
            // The compositor's say: reported as any size it gives.
            self.kept.set(None);
            self.requested.set(None);
            return false;
        }
        self.requested.set(Some(kept.size));
        if let Some(timer) = self.ask_again.get() {
            timer.start(0);
        }
        true
    }

    fn ask_again(&self) {
        let Some(kept) = self.undone() else {
            // It changed again meanwhile, or it's too late: a request left
            // standing would hold back what it reports.
            if self.requested.get() == self.kept.take().map(|kept| kept.size) {
                self.requested.set(None);
                self.host_resized();
            }
            return;
        };
        self.place(kept.size);
        self.kept.set(Some(KeptSize { asks: kept.asks.saturating_sub(1), ..kept }));
    }

    /// The user can't resize it: Qt has no such flag on Linux, and KWin
    /// holds a window whose minimum is its maximum, as KDE's fixed-size
    /// dialogs are.
    pub(super) fn set_resizable(&self, on: bool) {
        self.resizable.set(on);
        self.apply_min();
    }

    pub(super) fn width_fixed(&self) -> bool {
        self.window.int("maximumWidth") < WINDOW_SIZE_MAX
    }

    pub(super) fn is_maximized(&self) -> bool {
        self.window.window_states() & MAXIMIZED != 0
    }

    /// As KDE's maximize action does: full screen stays as it is.
    pub(super) fn set_maximized(&self, on: bool) {
        self.maximized.set(on);
        let states = self.window.window_states();
        let wanted = if on { states | MAXIMIZED } else { states & !MAXIMIZED };
        if wanted != states {
            self.state_changed.set(true);
            self.window.set_window_states(wanted);
        }
    }

    /// Brings it forward as `mq_raise_app` does a launch's: restored if
    /// minimized (keeping it maximized or in full screen), raised and
    /// activated. Without a launch's token, KWin's focus stealing
    /// prevention may only ask for attention.
    pub(super) fn present(&self) {
        let states = self.window.window_states();
        if states & MINIMIZED != 0 {
            self.window.set_window_states(states & !MINIMIZED);
        }
        self.window.invoke("raise");
        self.window.invoke("requestActivate");
    }

    /// The content sets the height: a minimum and a maximum at the height
    /// it has, so the user resizes only the width, as 2ksbox's launcher
    /// holds its content-sized dialogs.
    pub(super) fn set_height_locked(&self, locked: bool) {
        self.height_locked.set(locked);
        self.apply_min();
    }

    /// A fixed size holds the height too: then the app's.
    pub(super) fn height_locked(&self) -> bool {
        if self.resizable.get() { self.window.int("maximumHeight") < WINDOW_SIZE_MAX } else { self.height_locked.get() }
    }

    /// Full screen as Qt has it: what it asked the platform for, until the
    /// platform says otherwise.
    pub(super) fn in_full_screen(&self) -> bool {
        self.window.window_states() & FULL_SCREEN != 0
    }

    /// As KDE's full screen action does: the other states (maximized)
    /// stay, for when it comes back.
    pub(super) fn set_full_screen(&self, on: bool) {
        self.full_screen.set(on);
        let states = self.window.window_states();
        let wanted = if on { states | FULL_SCREEN } else { states & !FULL_SCREEN };
        if wanted != states {
            self.state_changed.set(true);
            self.window.set_window_states(wanted);
        }
    }

    /// Qt applied a state: on Wayland once the compositor has, and when
    /// the user changed it (the window manager's key). Only what the app
    /// didn't ask for is reported, a refusal too.
    fn states_changed(&self) {
        let now = self.in_full_screen();
        if self.full_screen.replace(now) != now {
            self.state_changed.set(true);
            self.events.emit(self.id, UiEvent::FullScreenChanged(now));
        }
        let now = self.is_maximized();
        if self.maximized.replace(now) != now {
            self.state_changed.set(true);
            self.events.emit(self.id, UiEvent::MaximizedChanged(now));
        }
        // Back to its own size: a frame set meanwhile is the one it takes.
        if self.window.window_states() & (MAXIMIZED | FULL_SCREEN | MINIMIZED) == 0 {
            if let Some(frame) = self.pending_frame.take() {
                self.set_frame(frame);
            }
            if self.pending_centre.replace(false) {
                self.centre();
            }
        }
    }

    /// The window's minimum is the content's and Kirigami's toolbar above
    /// it, in whole points, no larger than its screen takes.
    fn min_window_size(&self, min: Size) -> (i32, i32) {
        let min = self.capped(min);
        ((min.width as f64 + self.side()).ceil() as i32, (min.height as f64 + self.header()).ceil() as i32)
    }

    /// A minimum no larger than the content of a window filling its
    /// screen's available area (a machine's mode can be larger than a
    /// laptop's screen), in whole points.
    fn capped(&self, min: Size) -> Size {
        let Some((width, height)) = self.window.available_size() else { return min };
        let most =
            Size::new((width - self.side()).floor().max(0.0) as f32, (height - self.header()).floor().max(0.0) as f32);
        Size::new(min.width.min(most.width), min.height.min(most.height))
    }

    /// Another screen, another cap on the minimum.
    fn screen_changed(&self) {
        self.apply_min();
    }

    pub(super) fn apply_min(&self) {
        let min = self.min.get().map(|min| self.min_window_size(min));
        let fixed = !self.resizable.get();
        let current = |side: &str| self.window.real(side).round() as i32;
        let locked = (self.height_locked.get() || fixed).then(|| current("height"));
        // Nothing to set, or to take back.
        let held = self.window.int("maximumHeight") < WINDOW_SIZE_MAX || self.width_fixed();
        if min.is_none() && locked.is_none() && !held {
            return;
        }
        let (width, height) = min.unwrap_or((0, 0));
        let fixed_width = fixed.then(|| current("width"));
        self.window.set_int("maximumWidth", fixed_width.unwrap_or(WINDOW_SIZE_MAX));
        self.window.set_int("minimumWidth", fixed_width.unwrap_or(width));
        self.window.set_int("maximumHeight", locked.unwrap_or(WINDOW_SIZE_MAX));
        self.window.set_int("minimumHeight", locked.unwrap_or(height));
    }

    /// The minimum as Qt has it: the app's, if Qt has what it was given
    /// (capped by the screen). A locked height hides the minimum's.
    pub(super) fn min_size(&self) -> Size {
        // A fixed size hides the minimum: the app's.
        if !self.resizable.get() {
            return self.min.get().unwrap_or(Size::ZERO);
        }
        let (width, height) = (self.window.int("minimumWidth"), self.window.int("minimumHeight"));
        let locked = self.height_locked();
        match self.min.get() {
            Some(min) if self.min_window_size(min).0 == width && (locked || self.min_window_size(min).1 == height) => {
                min
            }
            _ => {
                Size::new((width as f64 - self.side()).max(0.0) as f32, (height as f64 - self.header()).max(0.0) as f32)
            }
        }
    }

    /// A size no smaller than the minimum.
    pub(super) fn at_least_min(&self, size: Size) -> Size {
        let min = self.min.get().map_or(Size::ZERO, |min| self.capped(min));
        Size::new(size.width.max(min.width), size.height.max(min.height))
    }

    /// Whether the window has drawn a frame: it's shown and laid out.
    pub(crate) fn has_rendered(&self) -> bool {
        self.header.get().is_some()
    }

    /// The first frame is laid out for real: the toolbar's height is known.
    fn rendered(&self) {
        if self.header.get().is_some() {
            return;
        }
        let header = self.window.real("height") - self.host.real("height");
        self.header.set(Some(header.max(0.0)));
        self.apply_min();
        if let Some(requested) = self.requested.get() {
            self.place(requested);
        }
        self.host_resized();
    }

    /// The host's height changed while the window's didn't: the toolbar
    /// did (a toolbar item taller than it, or one gone). The content keeps
    /// the size the core has; the window grows or shrinks instead. Only on
    /// the host's height: its width changes first when both do, while its
    /// height still lags the window's.
    fn toolbar_resized(&self) {
        let Some(header) = self.header.get() else { return };
        let now = (self.window.real("height") - self.host.real("height")).max(0.0);
        if (now - header).abs() < 0.5 {
            return;
        }
        self.header.set(Some(now));
        self.apply_min();
        // In full screen, maximized, or just out of either, the window's
        // size is the platform's, which wouldn't grow it: the content takes
        // the change. A menu bar back after full screen otherwise asked for
        // a taller window, which a tiled one never got, and the content's
        // size was never reported.
        if self.state_changed.replace(false) || self.in_full_screen() || self.is_maximized() {
            self.requested.set(None);
            self.host_resized();
            return;
        }
        match self.requested.get() {
            Some(size) => self.place(size),
            None => self.request(self.size.get()),
        }
    }

    /// The host changed size: report it, unless it's on its way to a size
    /// the core asked for.
    fn host_resized(&self) {
        if self.put_back() {
            return;
        }
        let size = self.host_size();
        if let Some(requested) = self.requested.get() {
            let close = (size.width - requested.width).abs() < 1.0 && (size.height - requested.height).abs() < 1.0;
            if !close || self.header.get().is_none() {
                return;
            }
            self.requested.set(None);
        }
        if self.size.replace(size) != size {
            self.events.emit(self.id, UiEvent::WindowResized(size));
        }
        self.report_frame();
    }

    /// Reports its restored frame if it changed, while it's neither
    /// maximized, minimized nor in full screen: its position as Qt has it
    /// on X11 (none on Wayland, where no client knows) and its content
    /// size.
    pub(super) fn report_frame(&self) {
        if self.window.window_states() & (MAXIMIZED | FULL_SCREEN | MINIMIZED) != 0
            || self.requested.get().is_some()
            || self.frame_held.get()
        {
            return;
        }
        let position = (crate::ffi::wayland_display().is_none())
            .then(|| mitsuami_core::Point::new(self.window.int("x") as f32, self.window.int("y") as f32));
        let frame = mitsuami_core::WindowFrame { position, size: self.size.get() };
        if self.frame.replace(Some(frame)) != Some(frame) {
            self.events.emit(self.id, UiEvent::FrameChanged(frame));
        }
    }

    pub(super) fn frame(&self) -> Option<mitsuami_core::WindowFrame> {
        self.frame.get()
    }

    pub(super) fn set_placement(&self, placement: mitsuami_core::Placement) {
        self.placement.set(Some(placement));
    }

    pub(super) fn placement(&self) -> Option<mitsuami_core::Placement> {
        self.placement.get()
    }

    /// Places and sizes it at the app's frame: no larger than the
    /// available area of the screen it lands on, and moved onto it (a
    /// screen unplugged since takes it to the window's own). Only its size
    /// on Wayland, where the compositor places windows.
    pub(super) fn set_frame(&self, frame: mitsuami_core::WindowFrame) {
        self.frame.set(Some(frame));
        // Shown and maximized, minimized or in full screen: the frame it goes back
        // to. One not shown yet is placed now, whatever it'll show as (Qt keeps the
        // states asked of a hidden window): on the screen it was left on.
        if self.shown() && self.window.window_states() & (MAXIMIZED | FULL_SCREEN | MINIMIZED) != 0 {
            self.pending_frame.set(Some(frame));
            return;
        }
        let at = frame.position.filter(|_| crate::ffi::wayland_display().is_none());
        let (x, y) = at.map_or((self.window.int("x"), self.window.int("y")), |p| (p.x as i32, p.y as i32));
        let area = self.window.screen_available_at(x, y);
        let header = self.header();
        // One whose content sets its height keeps it: the frame gives its width.
        let asked_height = if self.height_locked.get() { self.size.get().height } else { frame.size.height };
        let size = match area {
            Some((_, _, width, height)) => Size::new(
                frame.size.width.min(width as f32),
                asked_height.min((height as f64 - header).max(0.0) as f32),
            ),
            None => Size::new(frame.size.width, asked_height),
        };
        if !self.in_full_screen() {
            self.resize_to(size);
        }
        if let (Some(_), Some((left, top, width, height))) = (at, area) {
            self.framed.set(true);
            let outer = (size.width as f64 + self.side(), size.height as f64 + header);
            // The window manager's decoration (its title bar) is outside x/y: kept on
            // the screen too, so it can still be dragged.
            let (margin_x, margin_y) = self.window.content_origin(); // `QWindow::frameMargins` (left, top)
            // x, then y: reported once, where it ends.
            self.frame_held.set(true);
            self.window.set_int("x", x.min(left + width - outer.0 as i32).max(left + margin_x));
            self.window.set_int("y", y.min(top + height - outer.1 as i32).max(top + margin_y));
            self.frame_held.set(false);
            self.report_frame();
        }
    }

    /// Whether the app's frame placed it, so showing it doesn't centre it.
    pub(super) fn framed(&self) -> bool {
        self.framed.get()
    }

    /// Centres it on its screen's available area (X11; on Wayland the
    /// compositor places windows).
    pub(super) fn centre(&self) {
        self.framed.set(false);
        if crate::ffi::wayland_display().is_some() {
            return;
        }
        // Not shown yet: centred as it shows, at the size its first layout gives
        // it. Maximized, minimized or in full screen: centred as it's back.
        if !self.shown() {
            self.centre_on_show.set(true);
            return;
        }
        if self.window.window_states() & (MAXIMIZED | FULL_SCREEN | MINIMIZED) != 0 {
            self.pending_centre.set(true);
            return;
        }
        let (x, y) = (self.window.int("x"), self.window.int("y"));
        let Some((left, top, width, height)) = self.window.screen_available_at(x, y) else { return };
        // The decoration around x/y (its title bar above) is part of what's centred.
        let (margin_x, margin_y) = self.window.content_origin(); // `QWindow::frameMargins` (left, top)
        let (w, h) = (self.window.int("width") + 2 * margin_x, self.window.int("height") + margin_y + margin_x);
        self.window.set_int("x", left + ((width - w) / 2).max(0) + margin_x);
        self.window.set_int("y", top + ((height - h) / 2).max(0) + margin_y);
    }

    /// Whether it has been shown (Qt's `visible`).
    pub(super) fn shown(&self) -> bool {
        self.window.bool("visible")
    }

    /// Asked to be centred before it was shown: centred now, as it shows.
    pub(super) fn take_centre_on_show(&self) -> bool {
        self.centre_on_show.replace(false)
    }

    /// The content size of a window filling its screen's available area.
    pub(super) fn work_area(&self) -> Option<Size> {
        let (width, height) = self.window.available_size()?;
        Some(Size::new((width - self.side()).max(0.0) as f32, (height - self.header()).max(0.0) as f32))
    }

    fn request(&self, size: Size) {
        self.size.set(size);
        self.requested.set(Some(size));
        self.place(size);
    }

    /// Resizes it to what the app asked for, no smaller than its minimum,
    /// and reports the size it gets. Before it's shown, the core's size
    /// is what it asked for, reported now: the core lays out at the size it
    /// opened with until it hears, and the host reports only a size other
    /// than this one (an app that resized the window while building its
    /// content kept its first layout). A minimum that grows it is reported
    /// too.
    pub(super) fn resize_to(&self, asked: Size) {
        if !self.has_rendered() && self.size.replace(asked) != asked {
            self.events.emit(self.id, UiEvent::WindowResized(asked));
        }
        let size = self.at_least_min(asked);
        // Already that size (a frame that only moves it, the same size again): no
        // width or height change comes to clear a request, which would then hold
        // back every later report (`host_resized`, `report_frame`). The window's
        // own size is what's compared: the content's stays put while a sidebar's
        // column comes or goes, and the window is what must change.
        let host = self.host_size();
        let (width, height) = ((size.width as f64 + self.side()).round(), (size.height as f64 + self.header()).round());
        if self.has_rendered()
            && self.requested.get().is_none()
            && (self.window.real("width") - width).abs() < 1.0
            && (self.window.real("height") - height).abs() < 1.0
        {
            self.requested.set(None);
            self.kept.set(self.kept.get().filter(|kept| kept.size == size));
            if self.size.replace(host) != host {
                self.events.emit(self.id, UiEvent::WindowResized(host));
            }
            return;
        }
        self.requested.set(Some(size));
        self.place(size);
    }
}

impl State {
    pub(super) fn create_window(&mut self, id: NodeId, command: &Command) -> Widget {
        let events = self.events.clone();
        // A dialog's drawer holds only its own menus. Its modality comes
        // with its Create, so the drawer can come with the window.
        if let Command::Create { props, .. } = command
            && props.iter().any(|p| matches!(p, Prop::Modal { .. }))
        {
            self.menus.modal.insert(id);
        }
        let menu = self.menus.of(id);
        let drawer = drawer_qml(&menu, self.menus.modal.contains(&id));
        // The window is the same text every time, kept compiled; its
        // drawer has the app's menus in its text, compiled for it alone,
        // in the window's overlay as `Wiring::install` makes one.
        let window = QmlObject::load(&qml::window());
        crate::services::yield_navigation(window, &menu);
        if let Some(drawer) = &drawer
            && let Some(overlay) = window.object("overlay")
        {
            let object = QmlObject::load_once(&drawer.qml, Some(overlay));
            drawer.label(object);
            window.set_object("globalDrawer", Some(object));
        }
        let host = window.child("mitsuamiHost").expect("windows have a content host");
        let root = Rc::new(WindowRoot {
            id,
            window,
            host,
            events: events.clone(),
            size: Cell::new(Size::ZERO),
            requested: Cell::new(None),
            header: Cell::new(None),
            drawer: Cell::new(None),
            menu: RefCell::new(menu),
            toolbar: RefCell::new(Vec::new()),
            focused_first: Cell::new(false),
            full_screen: Cell::new(false),
            maximized: Cell::new(false),
            state_changed: Cell::new(false),
            resizable: Cell::new(true),
            min: Cell::new(None),
            height_locked: Cell::new(false),
            sidebar: Cell::new(None),
            sidebar_moved: Cell::new(false),
            frame: Cell::new(None),
            framed: Cell::new(false),
            pending_frame: Cell::new(None),
            pending_centre: Cell::new(false),
            centre_on_show: Cell::new(false),
            frame_held: Cell::new(false),
            placement: Cell::new(None),
            kept: Cell::new(None),
            ask_again: std::cell::OnceCell::new(),
        });
        let weak = Rc::downgrade(&root);
        let _ = root.ask_again.set(crate::ffi::Timer::new(move || {
            if let Some(root) = weak.upgrade() {
                root.ask_again();
            }
        }));
        // Its size undone before its content was laid out at it: the host
        // never changed, and wouldn't say.
        for signal in ["widthChanged(int)", "heightChanged(int)"] {
            let weak = Rc::downgrade(&root);
            window.connect(signal, move || {
                if let Some(root) = weak.upgrade()
                    && root.undone().is_some()
                {
                    root.host_resized();
                }
            });
        }
        // Moved: its restored frame (X11; Wayland doesn't say).
        for signal in ["xChanged(int)", "yChanged(int)"] {
            let weak = Rc::downgrade(&root);
            window.connect(signal, move || {
                if let Some(root) = weak.upgrade() {
                    root.report_frame();
                }
            });
        }
        let weak = Rc::downgrade(&root);
        window.connect("windowStateChanged(Qt::WindowState)", move || {
            if let Some(root) = weak.upgrade() {
                root.states_changed();
            }
        });
        let weak = Rc::downgrade(&root);
        window.connect("screenChanged(QScreen*)", move || {
            if let Some(root) = weak.upgrade() {
                root.screen_changed();
            }
        });
        for signal in ["widthChanged()", "heightChanged()"] {
            let root = Rc::downgrade(&root);
            let height = signal == "heightChanged()";
            host.connect(signal, move || {
                if let Some(root) = root.upgrade() {
                    if height {
                        root.toolbar_resized();
                    }
                    root.host_resized();
                }
            });
        }
        let weak = Rc::downgrade(&root);
        window.connect("frameSwapped()", move || {
            if let Some(root) = weak.upgrade() {
                root.rendered();
            }
        });
        // The app decides whether a window closes (e.g. to ask about
        // unsaved changes); the core destroys it if so.
        let e = events.clone();
        window.watch_close(move || e.emit(id, UiEvent::WindowCloseRequested));
        // One observer for every focus change: clicks, Tab, code.
        let (e, focused) = (events.clone(), Cell::new(None));
        window.connect("activeFocusItemChanged()", move || {
            let now = window.focus_item().and_then(|item| item.node()).map(node_from_key);
            let before = focused.replace(now);
            if before != now {
                if let Some(old) = before {
                    e.emit(old, UiEvent::FocusOut);
                }
                if let Some(new) = now {
                    e.emit(new, UiEvent::FocusIn);
                }
            }
        });
        let e = events.clone();
        window.connect("activeChanged()", move || e.emit(id, UiEvent::WindowActiveChanged(window.is_active())));
        let e = events.clone();
        window.connect("devicePixelRatioChanged()", move || e.emit(id, UiEvent::MetricsChanged));
        self.pending_show.push(id);
        if drawer.is_some()
            && let Some(wiring) = &self.menus.wiring
        {
            // Its drawer came with the window, if it has menus.
            root.drawer.set(window.object("globalDrawer"));
            wiring.connect(&root);
        }
        Widget::Window { root }
    }
}

/// Takes a toolbar item out of its window's page: its host out of the
/// toolbar's item first, which goes with the action, then the action out
/// of the page's `actions`.
pub(super) fn remove_toolbar_item(root: &WindowRoot, id: NodeId, host: QmlObject, action: QmlObject) {
    host.set_parent_item(None, 0);
    let page = root.window.child("mitsuamiPage").expect("windows have a page");
    page.set_object("mitsuamiAction", Some(action));
    page.invoke("mitsuamiRemove");
    page.set_object("mitsuamiAction", None);
    root.toolbar.borrow_mut().retain(|i| *i != id);
}

/// Takes a window's sidebar out of its page row: the content's page is
/// titled after the window again, and the content keeps its size.
pub(super) fn hide_sidebar(root: &WindowRoot) {
    let Some((_, page)) = root.sidebar.take() else { return };
    page.set_object("mitsuamiContent", None);
    // Read before: a row that lays out at once has stretched the content
    // over the sidebar's column by the time it's back.
    let size = root.size.get();
    root.window.invoke("mitsuamiHideSidebar");
    if let Some(content) = root.window.child("mitsuamiPage") {
        content.set_str("title", &root.window.str("title"));
    }
    if !size.is_empty() {
        root.resize_to(size);
    }
}

/// A sidebar's sections as the JSON its page reads (`qml::sidebar`).
pub(super) fn sections_json(sections: &[SidebarSectionData]) -> String {
    fn string(s: &str) -> String {
        let mut out = String::from("\"");
        for c in s.chars() {
            match c {
                '"' => out.push_str("\\\""),
                '\\' => out.push_str("\\\\"),
                c if (c as u32) < 0x20 => out.push_str(&format!("\\u{:04x}", c as u32)),
                c => out.push(c),
            }
        }
        out.push('"');
        out
    }
    let optional = |s: &Option<String>| s.as_deref().map_or("null".to_owned(), string);
    let sections: Vec<String> = sections
        .iter()
        .map(|section| {
            let items: Vec<String> = section
                .items
                .iter()
                .map(|item| {
                    format!(
                        r#"{{"title":{},"icon":{},"subtitle":{},"menu":{}}}"#,
                        string(&item.title),
                        optional(&item.icon),
                        optional(&item.subtitle),
                        !item.menu.is_empty()
                    )
                })
                .collect();
            format!(r#"{{"title":{},"items":[{}]}}"#, optional(&section.title), items.join(","))
        })
        .collect();
    format!("[{}]", sections.join(","))
}

/// Opens dialogs on this window, or the active one, and says which window
/// that is.
pub(crate) fn dialog_parent(handle: &KirigamiHandle, parent: Option<NodeId>) -> Option<(NodeId, Rc<WindowRoot>)> {
    let windows = handle.windows();
    // Not by `active`: a modal window's owner, which it blocks, reports it
    // too, and so do the owner's other dialogs.
    parent
        .and_then(|id| windows.iter().find(|(w, _)| *w == id))
        .or_else(|| windows.iter().find(|(_, root)| root.window.bool("mitsuamiFocused")))
        .or_else(|| windows.first())
        .cloned()
}
