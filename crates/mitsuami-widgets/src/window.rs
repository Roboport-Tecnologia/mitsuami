//! Windows the app opens while it runs.

use std::rc::Rc;

use mitsuami_model::{
    AnyView, CurrentWindow, Modality, NodeId, NodeRef, Placement, Prop, Size, Ui, UiEvent, View, WidgetKind,
    WindowFrame, WindowSize,
};
use mitsuami_reactive::{IntoValue, Signal, Value, computed, effect, inject, on_cleanup, provide, untrack};

/// A window the app opens while it runs: shown while `open` is true, with
/// its content built when it opens and disposed when it closes. Declare it
/// anywhere in the tree, next to the state that opens it; it closes with
/// the scope that declared it, and belongs to the window it's declared in.
///
/// The close button asks: [`bind`](Self::bind) closes it by setting the
/// flag, or [`on_close_request`](Self::on_close_request) lets the app
/// decide (to ask about unsaved changes, say). Without either, the close
/// button does nothing.
///
/// ```ignore
/// let editing = signal(false);
/// Column::new().children((
///     Button::new("Edit…").on_click(move || editing.set(true)),
///     Window::new("Machine").bind(editing).content(|| machine_form()),
/// ))
/// ```
///
/// In `view!`, its title is an attribute and its children are its content:
/// `<Window title="Machine" bind=editing>…</Window>`.
pub struct Window<T = Value<String>> {
    title: T,
    size: Value<WindowSize>,
    modality: Value<Option<Modality>>,
    open: Value<bool>,
    full_screen: Option<Signal<bool>>,
    maximized: Option<Signal<bool>>,
    frame: Option<Signal<Option<WindowFrame>>>,
    placement: Option<Value<Placement>>,
    resizable: Option<Value<bool>>,
    min_size: Option<Value<Size>>,
    on_open: Option<Rc<dyn Fn()>>,
    on_close_request: Option<Rc<dyn Fn()>>,
    on_active_changed: Option<Rc<dyn Fn(bool)>>,
    node_ref: Option<NodeRef>,
    content: Option<Rc<dyn Fn() -> AnyView>>,
}

impl Window {
    /// Open, 480 wide, as tall as its content.
    pub fn new(title: impl IntoValue<String>) -> Window {
        Window {
            title: title.into_value(),
            size: Value::Static(WindowSize::FitHeight(WindowSize::DEFAULT_WIDTH)),
            modality: Value::Static(None),
            open: Value::Static(true),
            full_screen: None,
            maximized: None,
            frame: None,
            placement: None,
            resizable: None,
            min_size: None,
            on_open: None,
            on_close_request: None,
            on_active_changed: None,
            node_ref: None,
            content: None,
        }
    }
}

impl<T> Window<T> {
    /// Its content size when it opens: a [`Size`](mitsuami_model::Size),
    /// [`WindowSize::FitHeight`] to fit the height to the content, or
    /// [`WindowSize::FollowHeight`] to follow it as it changes. Read each
    /// time it opens, as its modality is, so a change applies at the next
    /// opening.
    pub fn size(mut self, size: impl IntoValue<WindowSize>) -> Window<T> {
        self.size = size.into_value();
        self
    }

    /// Modal: while it's open, it blocks the window it's declared in
    /// ([`Modality::Window`], a sheet on macOS) or the whole app
    /// ([`Modality::Application`]), and stays above that window. Set
    /// before it opens. Like any dialog, Escape asks it to close, as its
    /// close button does (on AppKit a `ButtonRole::Cancel` button takes
    /// Escape first). A sheet has no close button: give its content a
    /// way out, e.g. that Cancel button.
    pub fn modal(mut self, modality: Modality) -> Window<T> {
        self.modality = Value::Static(Some(modality));
        self
    }

    /// Modal or not, as a value that can change: read each time it opens,
    /// so a change applies at the next opening.
    pub fn modality(mut self, modality: impl IntoValue<Option<Modality>>) -> Window<T> {
        self.modality = modality.into_value();
        self
    }

    /// Shown while true.
    pub fn open(mut self, open: impl IntoValue<bool>) -> Window<T> {
        self.open = open.into_value();
        self
    }

    /// Shown while the signal is true; the close button sets it false.
    pub fn bind(self, open: Signal<bool>) -> Window<T> {
        self.open(open).on_close_request(move || open.set(false))
    }

    /// In full screen while `full_screen` is true, the platform's own way:
    /// a Space of its own on macOS, the whole screen elsewhere, with the
    /// platform's own way out. The user can change it too (the title bar's
    /// button on macOS, the window manager's key), which sets the signal.
    pub fn full_screen(mut self, full_screen: Signal<bool>) -> Window<T> {
        self.full_screen = Some(full_screen);
        self
    }

    /// Maximized while `maximized` is true, as the platform maximizes a
    /// window: its screen's working area (on macOS, zoomed to fit it). The
    /// user can change it too (the title bar's button, a double-click on
    /// it, the window manager's key), which sets the signal.
    pub fn maximized(mut self, maximized: Signal<bool>) -> Window<T> {
        self.maximized = Some(maximized);
        self
    }

    /// Its restored frame (see [`WindowFrame`]): where it is and how large
    /// when it's neither maximized nor in full screen. A `Some` when it
    /// opens places and sizes it there, in place of its `size` and
    /// `placement` (moved onto a screen if it's on none any more, and no
    /// larger than that screen); setting it while it's open moves and
    /// resizes it. The platform fills it in as the window shows and keeps
    /// it as the user moves and resizes it, so an app saves it when the
    /// window closes and hands it back the next time to open it as it was
    /// left. Maximizing it doesn't change it.
    pub fn frame(mut self, frame: Signal<Option<WindowFrame>>) -> Window<T> {
        self.frame = Some(frame);
        self
    }

    /// Where it opens when its `frame` doesn't say: where the platform
    /// puts a new window (the default), or centred on its screen. Read each
    /// time it opens. To centre it while it's open, `Core::centre_window`.
    pub fn placement(mut self, placement: impl IntoValue<Placement>) -> Window<T> {
        self.placement = Some(placement.into_value());
        self
    }

    /// Whether the user can resize it; they can unless it's set false.
    /// The app can still size it, and a window that follows its content's
    /// height still does.
    pub fn resizable(mut self, resizable: impl IntoValue<bool>) -> Window<T> {
        self.resizable = Some(resizable.into_value());
        self
    }

    /// The smallest content size the user can make it. Smaller when it's
    /// set, it grows to it.
    pub fn min_size(mut self, size: impl IntoValue<Size>) -> Window<T> {
        self.min_size = Some(size.into_value());
        self
    }

    /// Called each time it opens, before its content is built: to start a
    /// form from what's saved, say.
    pub fn on_open(mut self, handler: impl Fn() + 'static) -> Window<T> {
        self.on_open = Some(Rc::new(handler));
        self
    }

    /// Called when the user asks to close it (the close button, ⌘W, Alt+F4).
    /// It stays open unless the app closes it.
    pub fn on_close_request(mut self, handler: impl Fn() + 'static) -> Window<T> {
        self.on_close_request = Some(Rc::new(handler));
        self
    }

    /// Called when it becomes the active window, the one taking keys, or stops being it.
    pub fn on_active_changed(mut self, handler: impl Fn(bool) + 'static) -> Window<T> {
        self.on_active_changed = Some(Rc::new(handler));
        self
    }

    /// Points `node` at the window while it's open, to bring it forward
    /// from code ([`NodeRef::present`]): `open.set(true)` alone does
    /// nothing to a window that's open behind other apps' windows.
    pub fn node_ref(mut self, node: NodeRef) -> Window<T> {
        self.node_ref = Some(node);
        self
    }

    /// What it shows, built each time it opens.
    pub fn content<V: View>(mut self, content: impl Fn() -> V + 'static) -> Window<T> {
        self.content = Some(Rc::new(move || AnyView::new(content())));
        self
    }
}

impl View for Window {
    /// A placeholder in the tree, which takes no room; the window is
    /// top-level.
    fn build(self, ui: &Ui) -> NodeId {
        let placeholder = ui.create(WidgetKind::Fragment, Vec::new());
        let Window {
            title,
            size,
            modality,
            open,
            full_screen,
            maximized,
            frame,
            placement,
            resizable,
            min_size,
            on_open,
            on_close_request,
            on_active_changed,
            node_ref,
            content,
        } = self;
        // The window it's declared in, which a modal window belongs to.
        let owner = inject::<CurrentWindow>().map(|w| w.0);
        let ui = ui.clone();
        let show = move || {
            // A frame to open at sizes it, before its first layout.
            let saved = frame.and_then(|f| f.get_untracked());
            // A window whose content sets its height keeps it so: the frame gives
            // only its width (and where it is). One that fitted its height once, or
            // followed it until the user resized it, opens as it was left.
            let opening = match (size.get(), saved) {
                (size, None) => size,
                (WindowSize::FollowHeight(_), Some(f)) => WindowSize::FollowHeight(f.size.width),
                (_, Some(f)) => f.size.into(),
            };
            let window = ui.create_window(String::new(), opening);
            if let Some(placement) = placement.as_ref().map(Value::get) {
                ui.set_prop(window, Prop::Placement(placement));
            }
            if let Some(modality) = modality.get() {
                // With no window to block, it blocks the app.
                let modality = if owner.is_some() { modality } else { Modality::Application };
                ui.set_prop(window, Prop::Modal { owner, modality });
            }
            let title = title.clone();
            let titled = ui.clone();
            effect(move || titled.set_prop(window, Prop::Title(title.get())));
            if let Some(min_size) = min_size.clone() {
                let ui = ui.clone();
                effect(move || ui.set_prop(window, Prop::MinSize(min_size.get())));
            }
            if let Some(full_screen) = full_screen {
                let filled = ui.clone();
                effect(move || filled.set_prop(window, Prop::FullScreen(full_screen.get())));
                ui.on_event(window, move |event| {
                    if let UiEvent::FullScreenChanged(on) = event {
                        full_screen.set(*on);
                    }
                });
            }
            if let Some(maximized) = maximized {
                let zoomed = ui.clone();
                effect(move || zoomed.set_prop(window, Prop::Maximized(maximized.get())));
                ui.on_event(window, move |event| {
                    if let UiEvent::MaximizedChanged(on) = event {
                        maximized.set(*on);
                    }
                });
            }
            if let Some(frame) = frame {
                let placed = ui.clone();
                effect(move || {
                    if let Some(frame) = frame.get() {
                        placed.set_prop(window, Prop::Frame(frame));
                    }
                });
                ui.on_event(window, move |event| {
                    if let UiEvent::FrameChanged(now) = event {
                        frame.set(Some(*now));
                    }
                });
            }
            if let Some(resizable) = resizable.clone() {
                let ui = ui.clone();
                effect(move || ui.set_prop(window, Prop::Resizable(resizable.get())));
            }
            provide(CurrentWindow(window));
            if let Some(node) = node_ref {
                node.attach(&ui, window);
            }
            if let Some(handler) = &on_open {
                handler();
            }
            if let Some(content) = &content {
                let root = content().build(&ui);
                ui.append_child(window, root);
            }
            if let Some(handler) = on_close_request.clone() {
                ui.on_event(window, move |event| {
                    if *event == UiEvent::WindowCloseRequested {
                        handler();
                    }
                });
            }
            if let Some(handler) = on_active_changed.clone() {
                ui.on_event(window, move |event| {
                    if let UiEvent::WindowActiveChanged(active) = event {
                        handler(*active);
                    }
                });
            }
            let ui = ui.clone();
            on_cleanup(move || ui.destroy(window));
        };
        // In a scope of its own even when it's always open, so what it
        // provides (its `CurrentWindow`) stays inside it.
        let open = computed(move || open.get());
        effect(move || {
            if open.get() {
                untrack(&show);
            }
        });
        placeholder
    }
}

impl Window {
    /// `<Window title="Machine" bind=editing>…</Window>`: a `Window<()>`
    /// until `title` is set, and only then a `View`.
    #[doc(hidden)]
    pub fn __tag() -> Window<()> {
        Window::new(String::new()).retitled(())
    }

    /// Its content, built each time it opens.
    #[doc(hidden)]
    pub fn __children<V: View>(self, content: impl Fn() -> V + 'static) -> Window {
        self.content(content)
    }
}

impl Window<()> {
    /// The title `view!` sets, which makes the window a `View`.
    #[doc(hidden)]
    pub fn title(self, title: impl IntoValue<String>) -> Window {
        self.retitled(title.into_value())
    }
}

impl<T> Window<T> {
    /// The same window with another title type.
    fn retitled<U>(self, title: U) -> Window<U> {
        let Window {
            title: _,
            size,
            modality,
            open,
            full_screen,
            maximized,
            frame,
            placement,
            resizable,
            min_size,
            on_open,
            on_close_request,
            on_active_changed,
            node_ref,
            content,
        } = self;
        Window {
            title,
            size,
            modality,
            open,
            full_screen,
            maximized,
            frame,
            placement,
            resizable,
            min_size,
            on_open,
            on_close_request,
            on_active_changed,
            node_ref,
            content,
        }
    }
}
