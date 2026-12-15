//! A style as the C API takes it: a value C refuses (NaN, an infinity, a
//! negative ratio) is left out, so the rest of the style still lands.

use mitsuami_calls::layout::{self, laid};
use mitsuami_calls::sys;
use mitsuami_model::style::Style;
use mitsuami_model::units::Length;

#[test]
fn a_value_c_refuses_is_left_out_and_the_rest_lands() {
    let style = Style {
        flex_grow: f32::NAN,
        width: Length::Px(f32::INFINITY),
        aspect_ratio: Some(-1.0),
        height: Length::Px(40.0),
        flex_shrink: 2.0,
        ..Style::default()
    };
    let laid = laid(&style);
    let mask = laid.info.mask;
    for bit in [sys::MIMI_LAYOUT_GROW_BIT, sys::MIMI_LAYOUT_WIDTH_BIT, sys::MIMI_LAYOUT_ASPECT_RATIO_BIT] {
        assert_eq!(mask & bit, 0, "{bit:#x} left out");
    }
    for bit in [sys::MIMI_LAYOUT_HEIGHT_BIT, sys::MIMI_LAYOUT_SHRINK_BIT, sys::MIMI_LAYOUT_PADDING_BIT] {
        assert_ne!(mask & bit, 0, "{bit:#x} kept");
    }
    assert_eq!(laid.gaps.len(), 3, "{:?}", laid.gaps);

    // What's left C takes.
    let info = laid.info();
    assert!(layout::changes(&info, &laid.rows, &laid.columns, "layoutInfo").is_ok());
}

#[test]
fn a_style_with_finite_values_is_sent_whole() {
    let laid = laid(&Style { flex_grow: 1.0, aspect_ratio: Some(1.5), ..Style::default() });
    assert_eq!(laid.info.mask, layout::ALL_BITS & !sys::MIMI_LAYOUT_GAP_BIT);
    assert!(laid.gaps.is_empty(), "{:?}", laid.gaps);
}
