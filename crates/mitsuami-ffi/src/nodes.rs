//! Making nodes, windows and the tree.

use super::*;

/// The widgets the C ABI makes so far.
#[repr(u32)]
#[derive(Clone, Copy)]
pub enum MitsuamiKind {
    Container = 0,
    Text = 1,
    Button = 2,
    ToggleButton = 3,
    Checkbox = 4,
    Switch = 5,
    TextInput = 6,
    PasswordInput = 7,
    SearchInput = 8,
    TextArea = 9,
    Separator = 10,
    Spinner = 11,
    Progress = 12,
    /// Tabs for the documents an app has open, as data: the app shows the
    /// chosen one itself.
    DocumentTabs = 13,
    /// The platform's drop-down: one of its options is always chosen.
    Select = 14,
    /// An icon: a name in the platform's own set, or the app's own.
    Icon = 15,
    /// Two panes, its two children, with a divider the user drags: the
    /// first pane's length is its `Number`, reported as `Changed` when the
    /// user moves it; a pane's least width (or height) stops it.
    Split = 16,
    /// The platform's tab view: its children are its pages, titled by its
    /// `TabTitles`, the shown one its `SelectedIndex`, reported as
    /// `Changed` when the user picks another.
    Tabs = 17,
    /// The platform's image view, showing pixels the app gives it
    /// (`mitsuami_set_image`).
    Image = 18,
    /// The platform's button that opens a menu of actions
    /// (`mitsuami_set_menu`), with a `Button`'s caption, icon and style.
    MenuButton = 19,
    /// The platform's popover, shown by its parent (a container) while
    /// its `PopoverShown`; the user dismisses it (`PopoverShownChanged`).
    Popover = 20,
    /// The platform's radio buttons, one per option: its `Options`, the
    /// chosen one its `SelectedIndex` (none when negative), reported as
    /// `Changed` when the user picks another.
    RadioGroup = 21,
    /// The platform's button with a menu of other actions beside its own
    /// (`mitsuami_set_menu`): a `Button`'s caption, icon, style and
    /// `Click`.
    SplitButton = 22,
    /// The platform's slider: its `Number` in its range
    /// (`mitsuami_set_range`), reported as `Changed` when the user moves it.
    Slider = 23,
    /// The platform's field for a whole number, with buttons that step it:
    /// its `Number` in its range, reported as `Changed`.
    NumberInput = 24,
    /// The platform's colour well: its colour (`mitsuami_set_color`'s
    /// `ColorValue`, fixed and opaque), reported as `Changed` with a
    /// `Color` value when the user picks another.
    ColorWell = 25,
    /// A file's or folder's own icon, as the platform's file manager shows
    /// it: its `File` (`mitsuami_set_text`), in a square of its
    /// `IconSize`, 16 points unless set; by name (its `FileLookup`), the
    /// icon of the name's type, or a plain folder's, with nothing read.
    FileIcon = 26,
    /// The window's sidebar, as macOS's System Settings and GNOME's
    /// Settings have: append it to the window itself
    /// (`mitsuami_append_child(window, sidebar)`), not to its content,
    /// which is what's beside it. Its items are
    /// `mitsuami_sidebar_set_sections`'s; the chosen one is its
    /// `SelectedIndex`, counting across sections (none when negative),
    /// reported as `Changed` when the user picks another. The platform
    /// draws and sizes it, and collapses it in a narrow window.
    Sidebar = 27,
    /// The platform's box around related content, under a heading if its
    /// `Title` isn't empty: a column of its children, as a container's.
    Group = 28,
    /// A host for one item of its window's toolbar, the bar across the top
    /// that shows the window's title (the unified NSToolbar, GTK's header
    /// bar, a CommandBar on WinUI, Kirigami's page toolbar): append what
    /// it shows to it, and it to the window, after the content. What's in
    /// it is laid out at its natural size; the platform places it, at the
    /// bar's trailing end. Destroy it to take it away.
    ToolbarItem = 29,
    /// A native surface the app presents to with its own GPU API (Vulkan,
    /// Metal, Direct3D, OpenGL), from any thread: it reports
    /// `SurfaceReady` once the native surface exists, then its size in
    /// pixels as `SurfaceResized`. See `mitsuami_surface_handles`.
    GpuSurface = 30,
}

pub(crate) fn widget_kind(kind: u32) -> Result<WidgetKind, String> {
    Ok(match kind {
        0 => WidgetKind::Container,
        1 => WidgetKind::Text,
        2 => WidgetKind::Button,
        3 => WidgetKind::ToggleButton,
        4 => WidgetKind::Checkbox,
        5 => WidgetKind::Switch,
        6 => WidgetKind::TextInput,
        7 => WidgetKind::PasswordInput,
        8 => WidgetKind::SearchInput,
        9 => WidgetKind::TextArea,
        10 => WidgetKind::Separator,
        11 => WidgetKind::Spinner,
        12 => WidgetKind::Progress,
        13 => WidgetKind::DocumentTabs,
        14 => WidgetKind::Select,
        15 => WidgetKind::Icon,
        16 => WidgetKind::Split,
        17 => WidgetKind::Tabs,
        18 => WidgetKind::Image,
        19 => WidgetKind::MenuButton,
        20 => WidgetKind::Popover,
        21 => WidgetKind::RadioGroup,
        22 => WidgetKind::SplitButton,
        23 => WidgetKind::Slider,
        24 => WidgetKind::NumberInput,
        25 => WidgetKind::ColorWell,
        26 => WidgetKind::FileIcon,
        27 => WidgetKind::Sidebar,
        28 => WidgetKind::Group,
        29 => WidgetKind::ToolbarItem,
        30 => WidgetKind::GpuSurface,
        _ => return Err(format!("unknown kind {kind}")),
    })
}

/// Makes a node of `kind` (a `MitsuamiKind`), in no tree yet; 0 if it
/// fails.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_create(kind: u32) -> u32 {
    guard(|| {
        let (ui, kind) = (ui()?, widget_kind(kind)?);
        let id = ui.create(kind, Vec::new());
        if kind == WidgetKind::Group {
            // A column, as the builder's Group is.
            ui.update_style(id, |s| {
                s.display = Display::Flex;
                s.flex_direction = FlexDirection::Column;
            });
        }
        Ok(id.raw32())
    })
    .unwrap_or(0)
}

/// Makes a scroll view along `axes` (`Vertical`, `Horizontal`, `Both`: 0
/// to 2) and the container it scrolls, which `*content` is set to: the
/// caller adds to that. The content keeps its natural length along the
/// scrolling axes and stretches across the other, a column unless it
/// scrolls only sideways. 0 if it fails.
///
/// # Safety
/// `content` is valid for a write.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_scroll_view(axes: u32, content: *mut u32) -> u32 {
    guard(|| {
        let axes = match axes {
            0 => ScrollAxes::Vertical,
            1 => ScrollAxes::Horizontal,
            2 => ScrollAxes::Both,
            _ => return Err(format!("bad scroll axes {axes}")),
        };
        let ui = ui()?;
        let direction = if axes == ScrollAxes::Horizontal { FlexDirection::Row } else { FlexDirection::Column };
        let outer = ui.create(WidgetKind::ScrollView, vec![Prop::ScrollAxes(axes)]);
        ui.update_style(outer, |s| {
            s.scroll_x = axes.horizontal();
            s.scroll_y = axes.vertical();
            s.flex_direction = direction;
        });
        let inner = ui.create(WidgetKind::Container, Vec::new());
        ui.update_style(inner, |s| {
            s.flex_shrink = 0.0;
            s.flex_direction = direction;
            s.align_self = (axes == ScrollAxes::Both).then_some(Align::Start);
        });
        ui.append_child(outer, inner);
        unsafe { *content = inner.raw32() };
        Ok(outer.raw32())
    })
    .unwrap_or(0)
}

/// Where a text area's first line starts on this platform, into `out` (top,
/// end, bottom, start, in points from its edges): what a hint laid over it
/// lines up with, where the platform's text area shows no placeholder.
///
/// # Safety
/// `out` holds four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_text_area_insets(out: *mut f32) -> bool {
    guard(|| {
        let insets = ui()?.metrics().text_area_insets;
        let values = [insets.top, insets.right, insets.bottom, insets.left];
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), out, 4) };
        Ok(())
    })
    .is_some()
}

/// A slider's or number field's range, and its step (where `step` is
/// positive; else the platform's default). Set it before its `Number`,
/// which it clamps.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_range(id: u32, min: f64, max: f64, step: f64) -> bool {
    guard(|| {
        finite("a range", &[min, max, step])?;
        if min > max {
            return Err(format!("an empty range {min}..{max}"));
        }
        let ui = ui()?;
        ui.set_prop(node(id), Prop::Range { min, max });
        if step > 0.0 {
            ui.set_prop(node(id), Prop::Step(Some(step)));
        }
        Ok(())
    })
    .is_some()
}

/// Scrolls a scroll view to this offset of its content, in points,
/// clamped to its content as laid out: past the end is the end. Call it
/// once layout has run (`mitsuami_frame`).
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_scroll_to(id: u32, x: f32, y: f32) -> bool {
    guard(|| {
        finite("a scroll position", &[x as f64, y as f64])?;
        let ui = ui()?;
        if ui.kind(node(id)) != Some(WidgetKind::ScrollView) {
            return Err(format!("node {id} isn't a scroll view"));
        }
        ui.scroll_to(node(id), Point::new(x, y));
        Ok(())
    })
    .is_some()
}

thread_local! {
    /// The windows whose app decides whether they close.
    pub(crate) static ASKING: std::cell::RefCell<std::collections::HashSet<u32>> = Default::default();
}

/// Opens a window with `title` and a content size in points; a negative
/// height follows the content's height, as a dialog's does. Closing it
/// destroys it, unless `mitsuami_set_asks_before_closing` says the app decides;
/// the app ends with its last window.
///
/// # Safety
/// The title is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_window(title: *const u8, title_len: usize, width: f32, height: f32) -> u32 {
    let mode = if height < 0.0 { MitsuamiWindowSize::FollowHeight } else { MitsuamiWindowSize::Fixed };
    unsafe { mitsuami_create_window_sized(title, title_len, mode as u32, width, height) }
}

/// How a window's content size is given, for `mitsuami_create_window_sized`.
#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum MitsuamiWindowSize {
    /// `width` × `height`.
    Fixed = 0,
    /// `width`, and the content's height at its first layout, so the window
    /// fits what each platform's controls add up to; an ordinary window
    /// after that.
    FitHeight = 1,
    /// `width`, and the content's height as it changes: the user resizes
    /// only its width (GTK: not at all).
    FollowHeight = 2,
    /// As `FollowHeight` until the user or `mitsuami_set_window_size`
    /// changes its height.
    FollowHeightUntilResized = 3,
    /// `width` and `height` as fractions (`0.0`–`1.0`) of the work area of
    /// the screen it opens on.
    Screen = 4,
}

/// Opens a window as `mitsuami_create_window` does, sized as `mode` (a
/// `MitsuamiWindowSize`) says; `height` is unused where the mode takes
/// only a width.
///
/// # Safety
/// The title is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_window_sized(
    title: *const u8,
    title_len: usize,
    mode: u32,
    width: f32,
    height: f32,
) -> u32 {
    guard(|| {
        finite("a window size", &[width as f64, height as f64])?;
        let ui = ui()?;
        let title = unsafe { string(title, title_len)? };
        let size = match mode {
            0 => WindowSize::Fixed(Size::new(width, height)),
            1 => WindowSize::FitHeight(width),
            2 => WindowSize::FollowHeight(width),
            3 => WindowSize::FollowHeightUntilResized(width),
            4 => WindowSize::Screen { width, height },
            _ => return Err(format!("unknown window size {mode}")),
        };
        let window = ui.create_window(title, size);
        let weak = ui.downgrade();
        ui.on_event(window, move |event| {
            if *event == UiEvent::WindowCloseRequested
                && !ASKING.with(|asking| asking.borrow().contains(&window.raw32()))
                && let Some(ui) = weak.upgrade()
            {
                ui.destroy(window);
            }
        });
        Ok(window.raw32())
    })
    .unwrap_or(0)
}

/// Resizes a window's content, in points; a window that follows its
/// content's height takes only the width. False if `window` isn't a
/// window.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_window_size(window: u32, width: f32, height: f32) -> bool {
    guard(|| {
        finite("a window size", &[width as f64, height as f64])?;
        let ui = ui()?;
        is_window(&ui, window)?;
        ui.set_window_size(node(window), Size::new(width, height));
        Ok(())
    })
    .is_some()
}

fn is_window(ui: &Ui, id: u32) -> Result<(), String> {
    match ui.kind(node(id)) {
        Some(WidgetKind::Window) => Ok(()),
        _ => Err(format!("node {id} isn't a window")),
    }
}

/// A window's content size in points, into `size` (width, height). False
/// if `window` isn't a window.
///
/// # Safety
/// `size` points to two floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_window_size(window: u32, size: *mut f32) -> bool {
    guard(|| {
        let ui = ui()?;
        is_window(&ui, window)?;
        let now = ui.window_size(node(window)).ok_or("not a window")?;
        unsafe {
            *size = now.width;
            *size.add(1) = now.height;
        }
        Ok(())
    })
    .is_some()
}

/// The smallest content size the user can make a window, in points; a
/// window smaller when it's set grows to it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_window_min_size(window: u32, width: f32, height: f32) -> bool {
    guard(|| {
        finite("a least window size", &[width as f64, height as f64])?;
        if !(width >= 0.0 && height >= 0.0) {
            return Err(format!("bad minimum size {width}×{height}"));
        }
        ui()?.set_prop(node(window), Prop::MinSize(Size::new(width, height)));
        Ok(())
    })
    .is_some()
}

/// Where a window goes and how large it is, as `FrameChanged` and
/// `mitsuami_window_frame` give it back: an app's saved frame, set as the
/// window opens. The position (when `has_position`) is the platform's own
/// desktop coordinates, a value to hand back, not to compute with; the
/// size is the content's, in points.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_window_frame(
    window: u32,
    has_position: bool,
    x: f32,
    y: f32,
    width: f32,
    height: f32,
) -> bool {
    guard(|| {
        finite("a window size", &[width as f64, height as f64])?;
        if has_position {
            finite("a window position", &[x as f64, y as f64])?;
        }
        if !(width > 0.0 && height > 0.0) {
            return Err(format!("bad window size {width}×{height}"));
        }
        let frame = mitsuami::core::WindowFrame {
            position: has_position.then(|| Point::new(x, y)),
            size: Size::new(width, height),
        };
        ui()?.set_prop(node(window), Prop::Frame(frame));
        Ok(())
    })
    .is_some()
}

/// A window's restored frame, as the user last left it (neither maximized
/// nor full screen), into `out` (x, y, width, height): for the app to save
/// and set again next time. False until the platform has said where it is;
/// `*has_position` false where a window can't know (Wayland).
///
/// # Safety
/// `has_position` is valid for a write, `out` holds four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_window_frame(window: u32, has_position: *mut bool, out: *mut f32) -> bool {
    guard(|| {
        let frame = ui()?
            .props(node(window))
            .into_iter()
            .find_map(|p| match p {
                Prop::Frame(frame) => Some(frame),
                _ => None,
            })
            .ok_or_else(|| format!("window {window} has no frame yet"))?;
        let at = frame.position.unwrap_or(Point::new(0.0, 0.0));
        let values = [at.x, at.y, frame.size.width, frame.size.height];
        unsafe {
            *has_position = frame.position.is_some();
            std::ptr::copy_nonoverlapping(values.as_ptr(), out, 4);
        }
        Ok(())
    })
    .is_some()
}

/// Whether the app decides if `window` closes. While it does, the user's asking to close it
/// (its close button, Escape on a modal one, quitting) only reports `CloseRequested`, and the
/// window stays until the app destroys it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_asks_before_closing(window: u32, asks: bool) -> bool {
    guard(|| {
        ui()?;
        ASKING.with(|asking| {
            let mut asking = asking.borrow_mut();
            if asks {
                asking.insert(window);
            } else {
                asking.remove(&window);
            }
        });
        Ok(())
    })
    .is_some()
}

/// Makes a window just made modal, before it shows: `modality` 0 blocks
/// `owner` (a sheet on macOS), 1 the whole app. Without an owner (0), it
/// blocks the whole app.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_modal(window: u32, owner: u32, modality: u32) -> bool {
    guard(|| {
        let owner = (owner != 0).then(|| node(owner));
        let modality = match (modality, owner) {
            (0, Some(_)) => Modality::Window,
            (0 | 1, _) => Modality::Application,
            _ => return Err(format!("bad modality {modality}")),
        };
        ui()?.set_prop(node(window), Prop::Modal { owner, modality });
        Ok(())
    })
    .is_some()
}

/// The bounds of a path's shapes, in its own units, into `out` (x, y,
/// width, height): for an app that pads an icon in a view box, to size it
/// against others. False if the data doesn't parse.
///
/// # Safety
/// The path data is as [`string`] says, and `out` holds four floats.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_vector_icon_bounds(data: MitsuamiStr, out: *mut f32) -> bool {
    guard(|| {
        let data = unsafe { string(data.ptr, data.len)? };
        let bounds = VectorIcon::new(&data)?.view_box();
        let out = unsafe { std::slice::from_raw_parts_mut(out, 4) };
        out.copy_from_slice(&[bounds.origin.x, bounds.origin.y, bounds.size.width, bounds.size.height]);
        Ok(())
    })
    .is_some()
}

/// Makes an icon showing the app's own icon, from path data as for
/// [`mitsuami_set_vector_icon`]; 0 if it fails. WinUI makes an icon a
/// `FontIcon` or a `PathIcon` by its first props, so an icon that will
/// show the app's own is made so.
///
/// # Safety
/// The path data is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_create_vector_icon(
    data: MitsuamiStr,
    view_x: f32,
    view_y: f32,
    view_width: f32,
    view_height: f32,
) -> u32 {
    guard(|| {
        finite("a view box", &[view_x as f64, view_y as f64, view_width as f64, view_height as f64])?;
        let data = unsafe { string(data.ptr, data.len)? };
        let icon = match view_width > 0.0 {
            true => VectorIcon::with_view_box(&data, Rect::new(view_x, view_y, view_width, view_height))?,
            false => VectorIcon::new(&data)?,
        };
        Ok(ui()?.create(WidgetKind::Icon, vec![Prop::VectorIcon(Some(icon))]).raw32())
    })
    .unwrap_or(0)
}

/// The app's own icon on an icon or a button, from path data in the SVG
/// syntax, fitted to its view box, or to its bounds if `view_width` isn't
/// positive. Empty data takes it away. False if the data doesn't parse.
///
/// # Safety
/// The path data is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_vector_icon(
    id: u32,
    data: MitsuamiStr,
    view_x: f32,
    view_y: f32,
    view_width: f32,
    view_height: f32,
) -> bool {
    guard(|| {
        finite("a view box", &[view_x as f64, view_y as f64, view_width as f64, view_height as f64])?;
        let data = unsafe { string(data.ptr, data.len)? };
        let icon = match data.trim() {
            "" => None,
            _ if view_width > 0.0 => {
                Some(VectorIcon::with_view_box(&data, Rect::new(view_x, view_y, view_width, view_height))?)
            }
            _ => Some(VectorIcon::new(&data)?),
        };
        ui()?.set_prop(node(id), Prop::VectorIcon(icon));
        Ok(())
    })
    .is_some()
}

/// What an image shows: `width × height` pixels of straight RGBA8, top
/// row first, `scale` pixels to a point (its natural size is the pixels'
/// over the scale).
///
/// # Safety
/// `rgba` points to `len` bytes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_image(
    id: u32,
    width: u32,
    height: u32,
    scale: f32,
    rgba: *const u8,
    len: usize,
) -> bool {
    guard(|| {
        if rgba.is_null() || (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4)) != Some(len) {
            return Err(format!("{width}×{height} RGBA8 pixels take {len} bytes"));
        }
        if scale.is_nan() || scale <= 0.0 {
            return Err(format!("bad image scale {scale}"));
        }
        let bytes = unsafe { std::slice::from_raw_parts(rgba, len) };
        let pixels = Pixels::new(width, height, bytes.to_vec()).scale(scale);
        ui()?.set_prop(node(id), Prop::Image(ImageSource::Pixels(pixels)));
        Ok(())
    })
    .is_some()
}

/// What an image shows: an image file the platform decodes (PNG and JPEG
/// everywhere, other formats where the platform reads them), read now. An
/// image that can't be read shows nothing.
///
/// # Safety
/// The path is as [`string`] says.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_image_file(id: u32, path: MitsuamiStr) -> bool {
    guard(|| {
        let path = unsafe { string(path.ptr, path.len)? };
        ui()?.set_prop(node(id), Prop::Image(ImageSource::File(path.into())));
        Ok(())
    })
    .is_some()
}

/// A GPU surface's cursor, an image of the app's: `width × height` pixels
/// of straight RGBA8, `scale` pixels to a point, the point that points at
/// `hotspot_x`, `hotspot_y` points from its top left.
///
/// # Safety
/// `rgba` points to `len` bytes.
#[unsafe(no_mangle)]
#[allow(clippy::too_many_arguments)]
pub unsafe extern "C" fn mitsuami_set_cursor_image(
    id: u32,
    width: u32,
    height: u32,
    scale: f32,
    rgba: *const u8,
    len: usize,
    hotspot_x: f32,
    hotspot_y: f32,
) -> bool {
    guard(|| {
        if rgba.is_null() || (width as usize).checked_mul(height as usize).and_then(|n| n.checked_mul(4)) != Some(len) {
            return Err(format!("{width}×{height} RGBA8 pixels take {len} bytes"));
        }
        if scale.is_nan() || scale <= 0.0 {
            return Err(format!("bad cursor scale {scale}"));
        }
        let bytes = unsafe { std::slice::from_raw_parts(rgba, len) };
        let pixels = Pixels::new(width, height, bytes.to_vec()).scale(scale);
        let cursor = mitsuami::core::Cursor::Image { pixels, hotspot: Point::new(hotspot_x, hotspot_y) };
        ui()?.set_prop(node(id), Prop::Cursor(cursor));
        Ok(())
    })
    .is_some()
}

/// Where the caret is on a GPU surface that takes text, in points from its
/// top left: the input method's candidate window opens by it. A negative
/// width: none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_text_cursor(id: u32, x: f32, y: f32, width: f32, height: f32) -> bool {
    guard(|| {
        finite("a text cursor", &[x as f64, y as f64, width as f64, height as f64])?;
        let caret = (width >= 0.0).then(|| Rect::new(x, y, width, height));
        ui()?.set_prop(node(id), Prop::TextCursor(caret));
        Ok(())
    })
    .is_some()
}

/// Puts `child` in `parent` at `index`, or last if `index` is past the end,
/// moving it from where it was. False if the tree wouldn't hold: see
/// [`place`].
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_insert_child(parent: u32, child: u32, index: usize) -> bool {
    guard(|| place(&ui()?, parent, child, Some(index))).is_some()
}

/// Puts `child` last in `parent`, among the children of its sort (see
/// [`place`]), moving it from where it was.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_append_child(parent: u32, child: u32) -> bool {
    guard(|| place(&ui()?, parent, child, None)).is_some()
}

/// Where a child goes among its siblings: a window's content, then its
/// toolbar items, then its sidebar; a container's content, then its
/// popovers. The backends lay them out in that order.
fn rank(kind: WidgetKind) -> u8 {
    match kind {
        WidgetKind::ToolbarItem | WidgetKind::Popover => 1,
        WidgetKind::Sidebar => 2,
        _ => 0,
    }
}

/// Puts `child` in `parent`, if the tree would hold: only containers hold
/// nodes, a scroll view one (its content), a tab view page containers, a
/// window its content, toolbar items and one sidebar; no node goes inside
/// itself, and windows go in nothing. `index` is clamped to where nodes of
/// the child's sort go (see [`rank`]); `None` puts it last there.
fn place(ui: &Ui, parent: u32, child: u32, index: Option<usize>) -> Result<(), String> {
    let kind_of = |id: u32| ui.kind(node(id)).ok_or_else(|| format!("no node {id}"));
    let (parent_kind, child_kind) = (kind_of(parent)?, kind_of(child)?);
    let mut up = Some(node(parent));
    while let Some(at) = up {
        if at == node(child) {
            return Err(format!("node {child} would go inside itself"));
        }
        up = ui.parent(at);
    }
    if !parent_kind.is_container() {
        return Err(format!("node {parent} is a {parent_kind:?}, which holds no nodes"));
    }
    let siblings: Vec<NodeId> = ui.children(node(parent)).into_iter().filter(|c| *c != node(child)).collect();
    let fault = match (parent_kind, child_kind) {
        (_, WidgetKind::Window) => Some("a window goes in no node"),
        (WidgetKind::ScrollView, _) if !siblings.is_empty() => {
            Some("a scroll view holds one node: put this in the content mitsuami_create_scroll_view gave")
        }
        (WidgetKind::Tabs, kind) if kind != WidgetKind::Container => Some("a tab view holds page containers"),
        (kind, WidgetKind::Sidebar | WidgetKind::ToolbarItem) if kind != WidgetKind::Window => {
            Some("sidebars and toolbar items go in windows")
        }
        (WidgetKind::Window, WidgetKind::Popover) => Some("a popover goes in a container, not a window"),
        (WidgetKind::Window, WidgetKind::Sidebar)
            if siblings.iter().any(|c| ui.kind(*c) == Some(WidgetKind::Sidebar)) =>
        {
            Some("a window has one sidebar")
        }
        _ => None,
    };
    if let Some(fault) = fault {
        return Err(format!("{fault} (node {child} in node {parent})"));
    }
    let rank_of = |c: &NodeId| ui.kind(*c).map_or(0, rank);
    let first = siblings.iter().filter(|c| rank_of(c) < rank(child_kind)).count();
    let last = siblings.iter().filter(|c| rank_of(c) <= rank(child_kind)).count();
    let index = index.map_or(last, |i| i.clamp(first, last));
    let before = ui.parent(node(child)).map(|p| p.raw32());
    ui.insert_child(node(parent), node(child), Some(index));
    // Tab views keep a title per page.
    sync_tabs(ui, parent);
    if let Some(before) = before.filter(|b| *b != parent) {
        sync_tabs(ui, before);
    }
    Ok(())
}

/// Destroys a node and everything in it.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_destroy(id: u32) -> bool {
    guard(|| {
        ASKING.with(|asking| asking.borrow_mut().remove(&id));
        forget_tabs(id);
        let ui = ui()?;
        let parent = ui.parent(node(id)).map(|p| p.raw32());
        ui.destroy(node(id));
        // A page gone from a tab view takes its title with it.
        if let Some(parent) = parent {
            sync_tabs(&ui, parent);
        }
        Ok(())
    })
    .is_some()
}
