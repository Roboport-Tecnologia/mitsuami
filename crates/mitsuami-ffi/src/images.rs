//! Images in memory and vector icons: what a property can't carry.

use mitsuami::core::{ImageSource, Pixels, Prop, Rect, VectorIcon};

use super::*;

/// Pixels in memory for `mimiSetImagePixels`: straight (not premultiplied)
/// RGBA8, top row first.
#[repr(C)]
pub struct MimiImagePixels {
    pub r#type: MimiStructureType,
    pub next: *const c_void,
    pub width: u32,
    pub height: u32,
    /// Bytes from one row's start to the next's; 0: `width * 4`, rows
    /// packed. More skips the rest of each row, so a part of a larger
    /// image needs no copy.
    pub rowPitch: u32,
    /// Pixels to a point; 0: 1. An image made at its window's scale
    /// factor is shown pixel for pixel.
    pub scale: f32,
    pub data: *const u8,
}

in_structure!(MimiImagePixels = MIMI_TYPE_IMAGE_PIXELS);

/// Shows pixels from memory in an image; they're copied, so `pixels` and
/// its data may go when this returns. A file is
/// `MIMI_TEXT_PROPERTY_IMAGE_FILE`.
///
/// # Safety
/// `pixels` points to a valid `MimiImagePixels`, whose `data` holds
/// `height` rows of `rowPitch` bytes (the last needs only `width * 4`).
///
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetImagePixels(image: MimiNode, pixels: *const MimiImagePixels) -> MimiResult {
    api("mimiSetImagePixels", &[("image", image.0)], || {
        kinds::node("mimiSetImagePixels", "image", image)?;
        let (ui, id) = crate::node(image)?;
        let image = unsafe { pixels_of(pixels, "pixels")? };
        crate::set_prop(&ui, id, Prop::Image(ImageSource::Pixels(image)))
    })
}

/// Gives an icon, or a button, an icon drawn from SVG path data
/// (`"M4 4h16v16H4z"`), in the text's colour as the platform's own icons
/// are. `viewBox` is the grid the path is drawn on, as an SVG file's (24
/// by 24 for most icon sets); NULL fits the path's own bounds. NULL
/// `pathData` takes the icon away.
///
/// # Safety
/// `pathData` is null or a NUL-terminated string; `viewBox` is null or
/// points to a rectangle.
///
/// @errors node
/// @param pathData optional
/// @param viewBox optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiSetVectorIcon(
    node: MimiNode,
    pathData: *const c_char,
    viewBox: *const MimiRect2Df,
) -> MimiResult {
    api("mimiSetVectorIcon", &[("node", node.0)], || {
        kinds::node("mimiSetVectorIcon", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let data = unsafe { text(pathData, "pathData")? };
        let icon = if pathData.is_null() {
            None
        } else {
            let icon = match unsafe { viewBox.as_ref() } {
                None => VectorIcon::new(&data),
                Some(b) => {
                    finite("viewBox", &[b.offset.x, b.offset.y, b.extent.width, b.extent.height].map(f64::from))?;
                    if b.extent.width <= 0.0 || b.extent.height <= 0.0 {
                        return Err(Error::of("viewBox", "empty", "viewBox has no area"));
                    }
                    VectorIcon::with_view_box(&data, Rect::new(b.offset.x, b.offset.y, b.extent.width, b.extent.height))
                }
            };
            Some(icon.map_err(|why| Error::of("pathData", "syntax", format!("pathData isn't SVG path data: {why}")))?)
        };
        crate::set_prop(&ui, id, Prop::VectorIcon(icon))
    })
}

/// Pixels the app passed (named `what` in messages), checked and copied.
///
/// # Safety
/// As `mimiSetImagePixels`' `pixels`.
pub(crate) unsafe fn pixels_of(pixels: *const MimiImagePixels, what: &str) -> Result<Pixels> {
    let (info, _) = unsafe { input(pixels, what, &[])? };
    let field = |name: &str| format!("{what}.{name}");
    let (width, height) = (info.width as usize, info.height as usize);
    if width == 0 || height == 0 {
        return Err(Error::of(what, "empty", format!("{what} is {width}×{height}: an image has pixels")));
    }
    let row = width
        .checked_mul(4)
        .ok_or_else(|| Error::of(&field("width"), "range", format!("{} is too large", field("width"))))?;
    let pitch = if info.rowPitch == 0 { row } else { info.rowPitch as usize };
    if pitch < row {
        return Err(Error::of(
            &field("rowPitch"),
            "range",
            format!("{} is {pitch}, less than a row's {row} bytes", field("rowPitch")),
        ));
    }
    let scale = if info.scale == 0.0 { 1.0 } else { info.scale };
    if !(scale.is_finite() && scale > 0.0) {
        return Err(Error::of(&field("scale"), "range", format!("{} is {scale}: above 0", field("scale"))));
    }
    // Its size in points is its pixels over the scale: a tiny scale makes
    // one no layout can hold.
    let natural = [f64::from(info.width) / f64::from(scale), f64::from(info.height) / f64::from(scale)];
    if natural.iter().any(|v| *v > MAX_POINTS) {
        return Err(Error::of(
            &field("scale"),
            "range",
            format!("{} is {scale}, which makes {width}×{height} pixels more than {MAX_POINTS} points", field("scale")),
        ));
    }
    if info.data.is_null() {
        return Err(Error::of(&field("data"), "null", format!("{} is NULL", field("data"))));
    }
    let size = (height - 1)
        .checked_mul(pitch)
        .and_then(|n| n.checked_add(row))
        .filter(|n| *n <= isize::MAX as usize)
        .ok_or_else(|| Error::of(what, "range", format!("{what} is too large")))?;
    let data = unsafe { std::slice::from_raw_parts(info.data, size) };
    // Copied once, straight into the shared buffer, when rows are packed.
    let rgba: std::sync::Arc<[u8]> = if pitch == row {
        data.into()
    } else {
        let mut rgba = Vec::with_capacity(row * height);
        for y in 0..height {
            rgba.extend_from_slice(&data[y * pitch..y * pitch + row]);
        }
        rgba.into()
    };
    Ok(Pixels::new(info.width, info.height, rgba).scale(scale))
}
