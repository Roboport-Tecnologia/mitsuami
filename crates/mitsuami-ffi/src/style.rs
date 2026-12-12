//! Style: layout.

use super::*;

/// A length: `Auto` (unit 0, so a zeroed length is auto), points (1), a
/// platform spacing token (2: `None`, `Xs`, `Sm`, `Md`, `Lg`, `Xl`,
/// `Indent` as 0 to 6 in `value`), a percentage of the container (3), or
/// the node's (4, `em`) or the platform body's (5, `rem`) font size, or
/// the node's natural size (6, `MaxContent`: a list's least or most size,
/// as high as its rows), or a fraction of a grid's free space (7, `fr`:
/// grid tracks only, elsewhere `Auto`).
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiLength {
    pub unit: u32,
    pub value: f32,
}

pub(crate) fn length(l: MitsuamiLength) -> Result<Length, String> {
    // NaN or an infinity would reach the layout, and every frame from it.
    if !l.value.is_finite() {
        return Err(format!("a length of {}: lengths are finite", l.value));
    }
    Ok(match l.unit {
        0 => Length::Auto,
        1 => Length::Px(l.value),
        2 => Length::Token(match l.value as u32 {
            0 => Spacing::None,
            1 => Spacing::Xs,
            2 => Spacing::Sm,
            3 => Spacing::Md,
            4 => Spacing::Lg,
            5 => Spacing::Xl,
            6 => Spacing::Indent,
            other => return Err(format!("bad spacing token {other}")),
        }),
        3 => Length::Percent(l.value),
        4 => Length::Em(l.value),
        5 => Length::Rem(l.value),
        6 => Length::MaxContent,
        7 => Length::Fr(l.value),
        other => return Err(format!("bad length unit {other}")),
    })
}

pub(crate) fn align(value: u32) -> Result<Option<Align>, String> {
    Ok(Some(match value {
        0 => return Ok(None),
        1 => Align::Start,
        2 => Align::End,
        3 => Align::Center,
        4 => Align::Stretch,
        5 => Align::Baseline,
        _ => return Err(format!("bad align {value}")),
    }))
}

/// Hides a node, or shows it again: it takes no room while hidden, and
/// keeps its layout for when it's back.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_hidden(id: u32, hidden: bool) -> bool {
    guard(|| {
        ui()?.update_style(node(id), |s| s.hidden = hidden);
        Ok(())
    })
    .is_some()
}

/// A node's frame as last laid out, relative to its native parent: x, y,
/// width and height in `out`. A node not laid out yet is at zero, so
/// read it once layout has run (a posted callback, after the change that
/// made it).
///
/// # Safety
/// `out` is valid for four writes.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_frame(id: u32, out: *mut f32) -> bool {
    guard(|| {
        let frame = ui()?.frame(node(id)).ok_or_else(|| format!("no node {id}"))?;
        let values = [frame.x(), frame.y(), frame.width(), frame.height()];
        unsafe { std::ptr::copy_nonoverlapping(values.as_ptr(), out, 4) };
        Ok(())
    })
    .is_some()
}

/// A container's direction: 0 a column (the default), 1 a row.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_direction(id: u32, row: bool) -> bool {
    let direction = if row { FlexDirection::Row } else { FlexDirection::Column };
    guard(|| {
        ui()?.update_style(node(id), |s| s.flex_direction = direction);
        Ok(())
    })
    .is_some()
}

/// The space between a container's children.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_gap(id: u32, gap: MitsuamiLength) -> bool {
    mitsuami_set_gaps(id, gap, gap)
}

/// The space between a grid's rows and between its columns, or a wrapping
/// row's lines and its children: CSS's `row-gap` and `column-gap`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_gaps(id: u32, row: MitsuamiLength, column: MitsuamiLength) -> bool {
    guard(|| {
        let (row, column) = (length(row)?, length(column)?);
        ui()?.update_style(node(id), |s| {
            s.row_gap = row;
            s.column_gap = column;
        });
        Ok(())
    })
    .is_some()
}

/// Padding, with start and end following the text's direction.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_padding(
    id: u32,
    top: MitsuamiLength,
    end: MitsuamiLength,
    bottom: MitsuamiLength,
    start: MitsuamiLength,
) -> bool {
    guard(|| {
        let edges = Edges { top: length(top)?, end: length(end)?, bottom: length(bottom)?, start: length(start)? };
        ui()?.update_style(node(id), |s| s.padding = edges);
        Ok(())
    })
    .is_some()
}

/// Takes a node out of its container's flow, placed by its insets from the
/// container's edges (auto: not placed by that edge), over the nodes in it
/// (a drawn backdrop behind a label, say); `absolute` false puts it back.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_position(
    id: u32,
    absolute: bool,
    top: MitsuamiLength,
    end: MitsuamiLength,
    bottom: MitsuamiLength,
    start: MitsuamiLength,
) -> bool {
    guard(|| {
        let inset = Edges { top: length(top)?, end: length(end)?, bottom: length(bottom)?, start: length(start)? };
        let position = if absolute { Position::Absolute } else { Position::Relative };
        ui()?.update_style(node(id), |s| {
            s.position = position;
            s.inset = inset;
        });
        Ok(())
    })
    .is_some()
}

/// Room kept around a node, outside it: top, end, bottom, start (end and
/// start follow the text direction).
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_margin(
    id: u32,
    top: MitsuamiLength,
    end: MitsuamiLength,
    bottom: MitsuamiLength,
    start: MitsuamiLength,
) -> bool {
    guard(|| {
        let edges = Edges { top: length(top)?, end: length(end)?, bottom: length(bottom)?, start: length(start)? };
        ui()?.update_style(node(id), |s| s.margin = edges);
        Ok(())
    })
    .is_some()
}

/// The least size the layout gives a node; auto: none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_min_size(id: u32, width: MitsuamiLength, height: MitsuamiLength) -> bool {
    guard(|| {
        let (width, height) = (length(width)?, length(height)?);
        ui()?.update_style(node(id), |s| {
            s.min_width = width;
            s.min_height = height;
        });
        Ok(())
    })
    .is_some()
}

/// The most size the layout gives a node; auto: none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_max_size(id: u32, width: MitsuamiLength, height: MitsuamiLength) -> bool {
    guard(|| {
        let (width, height) = (length(width)?, length(height)?);
        ui()?.update_style(node(id), |s| {
            s.max_width = width;
            s.max_height = height;
        });
        Ok(())
    })
    .is_some()
}

/// The size the layout gives a node; auto: its content's.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_size(id: u32, width: MitsuamiLength, height: MitsuamiLength) -> bool {
    guard(|| {
        let (width, height) = (length(width)?, length(height)?);
        ui()?.update_style(node(id), |s| {
            s.width = width;
            s.height = height;
        });
        Ok(())
    })
    .is_some()
}

/// How much of its container's free room, along the container's axis, a
/// node takes, against its siblings' grow; 0, the default: none.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_grow(id: u32, grow: f32) -> bool {
    guard(|| {
        finite("grow", &[grow as f64])?;
        ui()?.update_style(node(id), |s| s.flex_grow = grow);
        Ok(())
    })
    .is_some()
}

/// A grid track: as small as `min` and as large as `max` (CSS's
/// `minmax(min, max)`; both `Auto` is an auto track, both a length a fixed
/// one). `MaxContent` is the track's content's natural size, so a row
/// `minmax(0, max-content)` grows from nothing up to what's in it.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct MitsuamiTrack {
    pub min: MitsuamiLength,
    pub max: MitsuamiLength,
}

/// The tracks of a container's grid, made a grid by them: its rows' or
/// columns', in order. Its children fill them in order, a row (or column)
/// at a time.
pub(crate) unsafe fn tracks(tracks: *const MitsuamiTrack, count: usize) -> Result<Vec<Track>, String> {
    if count == 0 {
        return Ok(Vec::new());
    }
    if tracks.is_null() {
        return Err("no tracks".into());
    }
    let tracks = unsafe { std::slice::from_raw_parts(tracks, count) };
    tracks
        .iter()
        .map(|t| {
            Ok(match (length(t.min)?, length(t.max)?) {
                // A fraction can't be a least size: `{fr, fr}` is CSS's
                // plain `1fr`, which starts from its content's least size.
                (Length::Fr(min), Length::Fr(max)) if min == max => Track::Size(Length::Fr(min)),
                (min, max) => Track::MinMax(min, max),
            })
        })
        .collect()
}

/// A container's grid rows (`mitsuami_set_grid_columns` for its columns),
/// which make it a grid.
///
/// # Safety
/// `rows` points to `count` tracks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_grid_rows(id: u32, rows: *const MitsuamiTrack, count: usize) -> bool {
    guard(|| {
        let rows = unsafe { tracks(rows, count) }?;
        ui()?.update_style(node(id), |s| {
            s.display = Display::Grid;
            s.grid_template_rows = rows;
        });
        Ok(())
    })
    .is_some()
}

/// A container's grid columns, which make it a grid.
///
/// # Safety
/// `columns` points to `count` tracks.
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mitsuami_set_grid_columns(id: u32, columns: *const MitsuamiTrack, count: usize) -> bool {
    guard(|| {
        let columns = unsafe { tracks(columns, count) }?;
        ui()?.update_style(node(id), |s| {
            s.display = Display::Grid;
            s.grid_template_columns = columns;
        });
        Ok(())
    })
    .is_some()
}

/// Where a node's size starts before its container shares out the room
/// left or takes back what's missing (CSS's `flex-basis`): `Auto`, its own
/// size, by default; 0 for nodes that share the room by `grow` alone.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_basis(id: u32, basis: MitsuamiLength) -> bool {
    guard(|| {
        let basis = length(basis)?;
        ui()?.update_style(node(id), |s| s.flex_basis = basis);
        Ok(())
    })
    .is_some()
}

/// A container's children go on to another line (a row's) or column (a
/// column's) when they don't fit, as chips and tags do.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_wrap(id: u32, wrap: bool) -> bool {
    guard(|| {
        ui()?.update_style(node(id), |s| s.flex_wrap = wrap);
        Ok(())
    })
    .is_some()
}

/// How much a node gives up when its container's children don't fit,
/// against the others (weighted by their sizes, as CSS's `flex-shrink`);
/// 1 by default, 0 never.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_shrink(id: u32, shrink: f32) -> bool {
    guard(|| {
        finite("shrink", &[shrink as f64])?;
        if shrink.is_nan() || shrink < 0.0 {
            return Err(format!("bad shrink {shrink}"));
        }
        ui()?.update_style(node(id), |s| s.flex_shrink = shrink);
        Ok(())
    })
    .is_some()
}

/// How a container aligns its children across its direction: 0 unset,
/// then `Start`, `End`, `Center`, `Stretch`, `Baseline`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_align_items(id: u32, align_items: u32) -> bool {
    guard(|| {
        let value = align(align_items)?;
        ui()?.update_style(node(id), |s| s.align_items = value);
        Ok(())
    })
    .is_some()
}

/// How a node aligns itself in its container, over the container's
/// `align_items`: as for that.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_align_self(id: u32, align_self: u32) -> bool {
    guard(|| {
        let value = align(align_self)?;
        ui()?.update_style(node(id), |s| s.align_self = value);
        Ok(())
    })
    .is_some()
}

/// How a container spreads its children along its direction: 0 unset, then
/// `Start`, `End`, `Center`, `Stretch`, `SpaceBetween`, `SpaceAround`,
/// `SpaceEvenly`.
#[unsafe(no_mangle)]
pub extern "C" fn mitsuami_set_justify(id: u32, justify: u32) -> bool {
    guard(|| {
        let justify = match justify {
            0 => None,
            1 => Some(Justify::Start),
            2 => Some(Justify::End),
            3 => Some(Justify::Center),
            4 => Some(Justify::Stretch),
            5 => Some(Justify::SpaceBetween),
            6 => Some(Justify::SpaceAround),
            7 => Some(Justify::SpaceEvenly),
            _ => return Err(format!("bad justify {justify}")),
        };
        ui()?.update_style(node(id), |s| s.justify_content = justify);
        Ok(())
    })
    .is_some()
}

/// An error if any of `values` (named `what`) is NaN or an infinity: a
/// position or size that reaches the layout or the platform must be a
/// number.
pub(crate) fn finite(what: &str, values: &[f64]) -> Result<(), String> {
    match values.iter().find(|v| !v.is_finite()) {
        Some(v) => Err(format!("{what} takes finite numbers, not {v}")),
        None => Ok(()),
    }
}
