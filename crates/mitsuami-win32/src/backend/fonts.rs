//! Fonts: the message font (what dialogs and message boxes use), at each
//! window's DPI, scaled for the text styles.

use mitsuami_core::backend::FontSizes;
use mitsuami_core::{FontWeight, NodeId, TextStyle, WidgetKind, find_prop};

use super::State;
use crate::bindings as w;

#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) struct FontKey {
    pub dpi: u32,
    pub style: TextStyle,
    pub weight: Option<FontWeight>,
    pub italic: bool,
}

/// The message font at `dpi`.
fn message_font(dpi: u32) -> w::LOGFONTW {
    unsafe {
        let mut metrics =
            w::NONCLIENTMETRICSW { cbSize: size_of::<w::NONCLIENTMETRICSW>() as u32, ..Default::default() };
        _ = w::SystemParametersInfoForDpi(
            w::SPI_GETNONCLIENTMETRICS as u32,
            metrics.cbSize,
            (&mut metrics as *mut w::NONCLIENTMETRICSW).cast(),
            0,
            dpi,
        );
        metrics.lfMessageFont
    }
}

/// Win32 has no type ramp: sizes relative to the message font, in the
/// proportions Windows' own dialogs use for their headings.
fn style_ratio(style: TextStyle) -> f32 {
    match style {
        TextStyle::LargeTitle => 2.0,
        TextStyle::Title => 1.5,
        TextStyle::Headline => 1.25,
        TextStyle::Caption => 0.9,
        TextStyle::Body | TextStyle::Callout | TextStyle::Monospace => 1.0,
    }
}

pub(crate) fn font_sizes() -> FontSizes {
    let body = message_font(96).lfHeight.unsigned_abs() as f32;
    let size = |style| (body * style_ratio(style)).round();
    FontSizes {
        large_title: size(TextStyle::LargeTitle),
        title: size(TextStyle::Title),
        headline: size(TextStyle::Headline),
        body,
        callout: body,
        caption: size(TextStyle::Caption),
        monospace: body,
    }
}

fn weight_value(weight: FontWeight) -> i32 {
    match weight {
        FontWeight::Regular => 400,
        FontWeight::Medium => 500,
        FontWeight::Semibold => 600,
        FontWeight::Bold => 700,
    }
}

impl State {
    pub(crate) fn font(&mut self, key: FontKey) -> w::HFONT {
        *self.fonts.entry(key).or_insert_with(|| {
            let mut font = message_font(key.dpi);
            font.lfHeight = (font.lfHeight as f32 * style_ratio(key.style)).round() as i32;
            if key.style == TextStyle::Headline {
                font.lfWeight = w::FW_SEMIBOLD;
            }
            if key.style == TextStyle::Monospace {
                font.lfFaceName = [0; 32];
                for (slot, c) in font.lfFaceName.iter_mut().zip("Consolas".encode_utf16()) {
                    *slot = c;
                }
            }
            if let Some(weight) = key.weight {
                font.lfWeight = weight_value(weight);
            } else if font.lfWeight == 0 {
                font.lfWeight = w::FW_NORMAL;
            }
            font.lfItalic = key.italic as u8;
            unsafe { w::CreateFontIndirectW(&font) }
        })
    }

    /// Gives the node the font for its DPI and props.
    pub(crate) fn set_font(&mut self, id: NodeId) {
        let node = &self.nodes[&id];
        if !node.is_control() && node.kind != WidgetKind::Group {
            return;
        }
        let dpi = unsafe { w::GetDpiForWindow(node.inner) }.max(96);
        let font = if node.kind == WidgetKind::Icon {
            // Its size in points, 16 unless the app chose.
            let size = find_prop!(node.props, IconSize).unwrap_or(16.0);
            super::visual::icon_font((size * dpi as f32 / 96.0).round() as i32)
        } else {
            let key = if node.kind == WidgetKind::Text {
                FontKey {
                    dpi,
                    style: find_prop!(node.props, TextStyle).unwrap_or(TextStyle::Body),
                    weight: find_prop!(node.props, FontWeight),
                    italic: find_prop!(node.props, Italic).unwrap_or(false),
                }
            } else {
                FontKey { dpi, style: TextStyle::Body, weight: None, italic: false }
            };
            self.font(key)
        };
        let node = self.nodes.get_mut(&id).unwrap();
        node.dpi = dpi;
        unsafe { w::SendMessageW(node.inner, w::WM_SETFONT as u32, font as usize, 1) };
        // A drop-down button's arrow, at its new DPI.
        if node.kind == WidgetKind::MenuButton {
            super::apply::split_arrow(node.hwnd);
        }
        // A drop-down list's field is as high as its font makes it.
        if node.kind == WidgetKind::Select {
            let mut rect = w::RECT::default();
            unsafe { _ = w::GetWindowRect(node.hwnd, &mut rect) };
            let item = unsafe { w::SendMessageW(node.hwnd, w::CB_GETITEMHEIGHT as u32, usize::MAX, 0) } as i32;
            node.field = (rect.bottom - rect.top, item);
        }
    }

    /// A window moved to another DPI: fonts and places at the new one.
    pub(crate) fn rescale(&mut self, window: NodeId) {
        let Some(root) = self.nodes.get(&window).map(|n| n.hwnd) else { return };
        let ids: Vec<NodeId> = self
            .nodes
            .iter()
            .filter(|(_, n)| {
                n.kind != WidgetKind::Window && unsafe { w::GetAncestor(n.hwnd, w::GA_ROOT as u32) } == root
            })
            .map(|(id, _)| *id)
            .collect();
        for id in ids {
            self.set_font(id);
            self.place(id);
        }
    }
}
