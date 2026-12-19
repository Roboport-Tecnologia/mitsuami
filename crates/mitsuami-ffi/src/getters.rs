//! Reading a node's properties back: a getter per setter of `props.rs`.
//! What each gives is what the core holds for the node, which is what the
//! app set last or the user changed since (the core takes the user's
//! changes in as it reports them), and what the platform's control shows
//! once a turn has settled. A node that has none of a property has its
//! default, which each property's doc says, and `*set` is false. `*set`
//! is whether the node has one, whoever gave it: the library makes some
//! kinds with a property set already (a text area's lines).

use std::ffi::c_char;

use mitsuami::core::services::Shortcut;
use mitsuami::core::style::TextDirection;
use mitsuami::core::{Color, ImageSource, Key, NodeId, Prop, Suggestion, TextAlign, Ui, UiCore, find_prop};

use super::*;
use crate::props::{EnumTarget, bool_prop, color_prop, enum_target, number_prop, strings_prop, text_prop};

/// The prop of `like`'s kind that node `id` has, if it has one: that one
/// copied, not the node's others.
fn held(ui: &Ui, id: NodeId, like: &Prop) -> Option<Prop> {
    with_props(ui, id, |props| {
        props.iter().find(|p| std::mem::discriminant(*p) == std::mem::discriminant(like)).cloned()
    })
}

/// Calls `f` with node `id`'s props, borrowed: a getter copies only what
/// it gives.
fn with_props<R>(ui: &Ui, id: NodeId, f: impl FnOnce(&[Prop]) -> R) -> R {
    ui.core().with_props(id, f)
}

/// A property's value before any set, on a node of `ui`'s `id`'s kind:
/// `None` where it's the platform's own.
fn default_of<P: PartialEq + Copy, V: Copy>(
    table: &[(P, MimiNodeKind, Option<V>)],
    property: P,
    ui: &Ui,
    id: NodeId,
) -> Option<V> {
    let kind = nodes::kind_of(ui.kind(id).expect("checked to exist"));
    let of = |k: MimiNodeKind| table.iter().find(|(p, at, _)| *p == property && *at == k);
    of(kind).or_else(|| of(0)).and_then(|(_, _, value)| *value)
}

/// Writes whether the node has a value of its own where the app asked.
///
/// # Safety
/// `set` is null or valid for a write.
unsafe fn say_set(set: *mut MimiBool32, is: bool) {
    if let Some(set) = unsafe { set.as_mut() } {
        *set = events::flag(is);
    }
}

/// One of a node's texts, by the two-call idiom (§8): what
/// `mimiSetTextProperty` set, or the user typed since. One never set is
/// empty. A path is in the platform's encoding, as it's set.
///
/// # Safety
/// `countOutput` is valid for a write; `buffer` holds `capacityInput`
/// bytes.
///
/// @gets mimiSetTextProperty
/// @errors node SIZE_INSUFFICIENT
/// @param buffer optional len=capacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetTextProperty(
    node: MimiNode,
    property: MimiTextProperty,
    capacityInput: u32,
    countOutput: *mut u32,
    buffer: *mut c_char,
) -> MimiResult {
    api("mimiGetTextProperty", &[("node", node.0)], || {
        kinds::node("mimiGetTextProperty", "node", node)?;
        let (ui, id) = crate::node(node)?;
        // Read where the props keep it, not copied: a size query
        // (capacity 0) only counts it.
        let write = |bytes: &[u8]| unsafe { write_text(bytes, capacityInput, countOutput, buffer) };
        match text_prop(property, b"x", "value")? {
            Some(like) => {
                check_prop(&ui, id, &like)?;
                with_props(&ui, id, |props| {
                    let path = |path: &std::path::Path| write(paths::c_path(path).as_bytes());
                    match property {
                        MIMI_TEXT_PROPERTY_FILE => match props.iter().find_map(|p| match p {
                            Prop::File(p) => Some(p),
                            _ => None,
                        }) {
                            Some(p) => path(p),
                            None => write(b""),
                        },
                        MIMI_TEXT_PROPERTY_IMAGE_FILE => match props.iter().find_map(|p| match p {
                            Prop::Image(ImageSource::File(p)) => Some(p),
                            _ => None,
                        }) {
                            Some(p) => path(p),
                            None => write(b""),
                        },
                        _ => {
                            let text = props.iter().find_map(|p| match (property, p) {
                                (MIMI_TEXT_PROPERTY_TEXT, Prop::Text(v))
                                | (MIMI_TEXT_PROPERTY_LABEL, Prop::Label(v))
                                | (MIMI_TEXT_PROPERTY_TITLE, Prop::Title(v))
                                | (MIMI_TEXT_PROPERTY_VALUE, Prop::Value(v))
                                | (MIMI_TEXT_PROPERTY_PLACEHOLDER, Prop::Placeholder(v))
                                | (MIMI_TEXT_PROPERTY_TOOLTIP, Prop::Tooltip(v))
                                | (MIMI_TEXT_PROPERTY_ICON, Prop::Icon(v)) => Some(v.as_str()),
                                (MIMI_TEXT_PROPERTY_ERROR, Prop::Error(v)) => Some(v.as_deref().unwrap_or("")),
                                _ => None,
                            });
                            write(text.unwrap_or("").as_bytes())
                        }
                    }
                })
            }
            // Not props: any node has them.
            None => {
                let a11y = ui.a11y(id).unwrap_or_default();
                let value = match property {
                    MIMI_TEXT_PROPERTY_TEST_ID => ui.test_id(id),
                    MIMI_TEXT_PROPERTY_A11Y_LABEL => a11y.label,
                    MIMI_TEXT_PROPERTY_A11Y_DESCRIPTION => a11y.description,
                    MIMI_TEXT_PROPERTY_A11Y_VALUE => a11y.value,
                    _ => unreachable!("text_prop knows its properties"),
                };
                write(value.unwrap_or_default().as_bytes())
            }
        }
    })
}

/// One of a node's flags: what `mimiSetBoolProperty` set, or the user
/// changed since (a checkbox ticked, a window maximized). `*set`, if
/// given, is whether the node has a value of its own; without one,
/// `*value` is the property's default, and false where that's the
/// platform's own.
///
/// # Safety
/// `set` is null or valid for a write; `value` is valid for a write.
///
/// @gets mimiSetBoolProperty
/// @errors node
/// @param set optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetBoolProperty(
    node: MimiNode,
    property: MimiBoolProperty,
    set: *mut MimiBool32,
    value: *mut MimiBool32,
) -> MimiResult {
    api("mimiGetBoolProperty", &[("node", node.0)], || {
        kinds::node("mimiGetBoolProperty", "node", node)?;
        let out = unsafe { out_ref(value, "value")? };
        let (ui, id) = crate::node(node)?;
        let has: Option<bool> = match bool_prop(property, true)? {
            Some(on) => {
                check_prop(&ui, id, &on)?;
                held(&ui, id, &on).map(|p| p == on)
            }
            // Not props: on is set, off is as it started.
            None => {
                let menu_set = |props: &[Prop]| match property {
                    MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU => find_prop!(props, ContextMenuOnOpen).flatten().is_some(),
                    _ => find_prop!(props, MenuOnOpen).flatten().is_some(),
                };
                let on = match property {
                    MIMI_BOOL_PROPERTY_A11Y_HIDDEN => ui.a11y(id).is_some_and(|a| a.hidden),
                    MIMI_BOOL_PROPERTY_REPORTS_SIZE => {
                        STATE.with(|s| s.borrow().as_ref().is_some_and(|s| s.sizes.contains_key(&id.raw())))
                    }
                    MIMI_BOOL_PROPERTY_BUILDS_CONTEXT_MENU | MIMI_BOOL_PROPERTY_BUILDS_BUTTON_MENU => {
                        with_props(&ui, id, menu_set)
                    }
                    _ => unreachable!("bool_prop knows its properties"),
                };
                on.then_some(true)
            }
        };
        let start = default_of(defaults::BOOLS, property, &ui, id).is_some_and(boolean);
        *out = events::flag(has.unwrap_or(start));
        unsafe { say_set(set, has.is_some()) };
        Ok(())
    })
}

/// One of a node's numbers: what `mimiSetNumberProperty` set, or the user
/// changed since (a slider dragged). `*set`, if given, is whether the node
/// has a value of its own; without one, `*value` is the property's
/// default, and 0 where that's the platform's own.
///
/// # Safety
/// `set` is null or valid for a write; `value` is valid for a write.
///
/// @gets mimiSetNumberProperty
/// @errors node
/// @param set optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetNumberProperty(
    node: MimiNode,
    property: MimiNumberProperty,
    set: *mut MimiBool32,
    value: *mut f64,
) -> MimiResult {
    api("mimiGetNumberProperty", &[("node", node.0)], || {
        kinds::node("mimiGetNumberProperty", "node", node)?;
        let out = unsafe { out_ref(value, "value")? };
        let (ui, id) = crate::node(node)?;
        // Any value each property takes, for its prop's kind.
        let like = number_prop(property, 1.0)?;
        check_prop(&ui, id, &like)?;
        let has = held(&ui, id, &like).map(|p| match p {
            Prop::Number(v) => v,
            Prop::IconSize(v) => f64::from(v),
            // None: as many as fit, which the app says with 0.
            Prop::MaxLines(v) => f64::from(v.unwrap_or(0)),
            Prop::Lines(v) => f64::from(v),
            // None: not known yet, which the app says with a negative.
            Prop::Progress(v) => v.unwrap_or(-1.0),
            _ => unreachable!("number_prop's props"),
        });
        *out = has.or_else(|| default_of(defaults::NUMBERS, property, &ui, id)).unwrap_or(0.0);
        unsafe { say_set(set, has.is_some()) };
        Ok(())
    })
}

/// A node's range, as `mimiSetNumberRange` set it: `*step` is 0 for none.
/// `*set`, if given, is whether it was set; without, each is 0 and the
/// range is the platform's own.
///
/// # Safety
/// `set` is null or valid for a write; `min`, `max` and `step` are valid
/// for writes.
///
/// @gets mimiSetNumberRange
/// @errors node
/// @param set optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetNumberRange(
    node: MimiNode,
    set: *mut MimiBool32,
    min: *mut f64,
    max: *mut f64,
    step: *mut f64,
) -> MimiResult {
    api("mimiGetNumberRange", &[("node", node.0)], || {
        kinds::node("mimiGetNumberRange", "node", node)?;
        let (low, high) = unsafe { (out_ref(min, "min")?, out_ref(max, "max")?) };
        let by = unsafe { out_ref(step, "step")? };
        let (ui, id) = crate::node(node)?;
        let (range, step) = with_props(&ui, id, |props| {
            let range = props.iter().find_map(|p| match p {
                Prop::Range { min, max } => Some((*min, *max)),
                _ => None,
            });
            (range, find_prop!(props, Step).flatten())
        });
        (*low, *high) = range.unwrap_or((0.0, 0.0));
        *by = step.unwrap_or(0.0);
        unsafe { say_set(set, range.is_some()) };
        Ok(())
    })
}

/// One of a node's choices: what `mimiSetEnumProperty` set, a value of the
/// enum the property names. `*set`, if given, is whether the node has a
/// value of its own; without one, `*value` is the property's default.
///
/// # Safety
/// `set` is null or valid for a write; `value` is valid for a write.
///
/// @gets mimiSetEnumProperty
/// @errors node
/// @param set optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetEnumProperty(
    node: MimiNode,
    property: MimiEnumProperty,
    set: *mut MimiBool32,
    value: *mut i32,
) -> MimiResult {
    api("mimiGetEnumProperty", &[("node", node.0)], || {
        kinds::node("mimiGetEnumProperty", "node", node)?;
        let out = unsafe { out_ref(value, "value")? };
        let (ui, id) = crate::node(node)?;
        let takes = enum_values(property);
        let Some((_, first)) = takes.first() else {
            return Err(unknown("property", property, "MimiEnumProperty"));
        };
        let style = ui.style(id).unwrap_or_default();
        let has: Option<i32> = match first {
            EnumTarget::Prop(like) => {
                check_prop(&ui, id, like)?;
                let prop = held(&ui, id, like);
                takes
                    .iter()
                    .find(|(_, t)| matches!(t, EnumTarget::Prop(p) if Some(p) == prop.as_ref()))
                    .map(|(v, _)| *v)
            }
            // Style, which any node has: unset, an alignment is none and a
            // direction its parent's.
            EnumTarget::Align(_) => align_value(&takes, style.text_align),
            EnumTarget::Direction(_) => {
                Some(style.direction).filter(|d| *d != TextDirection::Inherit).and_then(|d| direction_value(&takes, d))
            }
        };
        *out = has.or_else(|| default_of(defaults::ENUMS, property, &ui, id)).unwrap_or(0);
        unsafe { say_set(set, has.is_some()) };
        Ok(())
    })
}

/// Each value an enum property takes, and what it sets.
type EnumValues = std::rc::Rc<Vec<(i32, EnumTarget)>>;

/// The setter's own table, read the other way: each value `property`
/// takes, and what it sets. Made once per property and thread, as a set
/// reads first: trying every value each time cost a getter 25 times the
/// others'. Enums' values are small.
fn enum_values(property: MimiEnumProperty) -> EnumValues {
    thread_local! {
        static VALUES: RefCell<HashMap<MimiEnumProperty, EnumValues>> = RefCell::default();
    }
    if let Some(known) = VALUES.with(|v| v.borrow().get(&property).cloned()) {
        return known;
    }
    let takes: Vec<(i32, EnumTarget)> =
        (0..64).filter_map(|v| enum_target(property, v).ok().map(|target| (v, target))).collect();
    let takes = std::rc::Rc::new(takes);
    // Only a property there is: an app's unknown ones aren't kept.
    if !takes.is_empty() {
        VALUES.with(|v| v.borrow_mut().insert(property, takes.clone()));
    }
    takes
}

fn align_value(takes: &[(i32, EnumTarget)], align: Option<TextAlign>) -> Option<i32> {
    let align = align?;
    takes.iter().find(|(_, t)| matches!(t, EnumTarget::Align(a) if *a == align)).map(|(v, _)| *v)
}

fn direction_value(takes: &[(i32, EnumTarget)], direction: TextDirection) -> Option<i32> {
    takes.iter().find(|(_, t)| matches!(t, EnumTarget::Direction(d) if *d == direction)).map(|(v, _)| *v)
}

/// One of a node's colours: what `mimiSetColorProperty` set, or the user
/// picked since (a colour well). `*set`, if given, is whether the node has
/// a colour of its own; without one it's the platform's, and `*value` is
/// zero.
///
/// # Safety
/// `set` is null or valid for a write; `value` is valid for a write.
///
/// @gets mimiSetColorProperty
/// @errors node
/// @param set optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetColorProperty(
    node: MimiNode,
    property: MimiColorProperty,
    set: *mut MimiBool32,
    value: *mut MimiColor,
) -> MimiResult {
    api("mimiGetColorProperty", &[("node", node.0)], || {
        kinds::node("mimiGetColorProperty", "node", node)?;
        let out = unsafe { out_ref(value, "value")? };
        let (ui, id) = crate::node(node)?;
        let like = color_prop(property, Color::Rgba(0, 0, 0, 255))?;
        check_prop(&ui, id, &like)?;
        let has = held(&ui, id, &like).map(|p| match p {
            Prop::TextColor(c) | Prop::ColorValue(c) => props::color_value(c),
            _ => unreachable!("color_prop's props"),
        });
        *out = has.unwrap_or(MimiColor { semantic: MIMI_SEMANTIC_COLOR_NONE, r: 0, g: 0, b: 0, a: 0 });
        unsafe { say_set(set, has.is_some()) };
        Ok(())
    })
}

/// One of a node's lists of strings: `*valueCount` is how many it has
/// (0 for one never set), and the string at `index`, if there's one, is
/// given by the two-call idiom (§8). With `index` past the last, only the
/// count is: `*countOutput` is 0.
///
/// # Safety
/// `valueCount` and `countOutput` are valid for writes; `buffer` holds
/// `capacityInput` bytes.
///
/// @gets mimiSetStringsProperty
/// @errors node SIZE_INSUFFICIENT
/// @param buffer optional len=capacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetStringsProperty(
    node: MimiNode,
    property: MimiStringsProperty,
    index: u32,
    valueCount: *mut u32,
    capacityInput: u32,
    countOutput: *mut u32,
    buffer: *mut c_char,
) -> MimiResult {
    api("mimiGetStringsProperty", &[("node", node.0)], || {
        kinds::node("mimiGetStringsProperty", "node", node)?;
        let count = unsafe { out_ref(valueCount, "valueCount")? };
        let written = unsafe { out_ref(countOutput, "countOutput")? };
        (*count, *written) = (0, 0);
        let (ui, id) = crate::node(node)?;
        // How many there are and the one asked for, copied alone: reading
        // each in turn stays linear.
        let pick = |values: Option<&Vec<String>>| {
            (values.map_or(0, Vec::len), values.and_then(|v| v.get(index as usize)).cloned())
        };
        let (len, value) = match strings_prop(property, Vec::new())? {
            Some(like) => {
                check_prop(&ui, id, &like)?;
                with_props(&ui, id, |props| {
                    pick(props.iter().find_map(|p| match (property, p) {
                        (MIMI_STRINGS_PROPERTY_OPTIONS, Prop::Options(v))
                        | (MIMI_STRINGS_PROPERTY_TAB_ICONS, Prop::TabIcons(v)) => Some(v),
                        _ => None,
                    }))
                })
            }
            // A tab view's: the app's titles, which it shows those its
            // pages reach of. Document tabs' are the core's, in the order
            // the user left them.
            None => {
                check_prop(&ui, id, &Prop::TabTitles(Vec::new()))?;
                if ui.kind(id) == Some(mitsuami::core::WidgetKind::DocumentTabs) {
                    with_props(&ui, id, |props| {
                        pick(props.iter().find_map(|p| match p {
                            Prop::TabTitles(v) => Some(v),
                            _ => None,
                        }))
                    })
                } else {
                    STATE.with(|s| pick(s.borrow().as_ref().and_then(|s| s.tab_titles.get(&id.raw()))))
                }
            }
        };
        *count =
            u32::try_from(len).map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "too many to count"))?;
        match value {
            Some(value) => unsafe { write_string(&value, capacityInput, countOutput, buffer) },
            None => Ok(()),
        }
    })
}

/// One of a node's indices: what `mimiSetIndexProperty` set, or the user
/// chose since; -1 for none. `*set`, if given, is whether the node has a
/// value of its own; without one, `*index` is the property's default.
///
/// # Safety
/// `set` is null or valid for a write; `index` is valid for a write.
///
/// @gets mimiSetIndexProperty
/// @errors node
/// @param set optional
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetIndexProperty(
    node: MimiNode,
    property: MimiIndexProperty,
    set: *mut MimiBool32,
    index: *mut i32,
) -> MimiResult {
    api("mimiGetIndexProperty", &[("node", node.0)], || {
        kinds::node("mimiGetIndexProperty", "node", node)?;
        let out = unsafe { out_ref(index, "index")? };
        let (ui, id) = crate::node(node)?;
        if property != MIMI_INDEX_PROPERTY_SELECTED {
            return Err(unknown("property", property, "MimiIndexProperty"));
        }
        check_prop(&ui, id, &Prop::SelectedIndex(None))?;
        // A tab view's page chosen before it had that many is the app's
        // choice until it has: document tabs show one they have meanwhile.
        let wanted = STATE.with(|s| s.borrow().as_ref().and_then(|s| s.tab_wanted.get(&id.raw()).copied()));
        let has = match wanted {
            Some(i) => Some(i32::try_from(i).unwrap_or(-1)),
            None => with_props(&ui, id, |props| find_prop!(props, SelectedIndex))
                .map(|i| i.and_then(|i| i32::try_from(i).ok()).unwrap_or(-1)),
        };
        *out = has.or_else(|| default_of(defaults::INDEXES, property, &ui, id)).unwrap_or(-1);
        unsafe { say_set(set, has.is_some()) };
        Ok(())
    })
}

/// A node's layout, as `mimiSetLayout` set it and as it started: every
/// field of `*layoutInfo` is filled, and its `mask` names them all but
/// the grid's tracks, so the struct can be given back to `mimiSetLayout`
/// as it is, or with a field changed. `gap` is the rows' gap. A grid's
/// tracks are counted (`gridRowCount`, `gridColumnCount`) and their
/// pointers NULL: `mimiGetGridTracks` gives them.
///
/// # Safety
/// `layoutInfo` points to a `MimiLayoutInfo`, its `type` set.
///
/// @gets mimiSetLayout
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetLayout(node: MimiNode, layoutInfo: *mut MimiLayoutInfo) -> MimiResult {
    api("mimiGetLayout", &[("node", node.0)], || {
        kinds::node("mimiGetLayout", "node", node)?;
        let out = unsafe { out_ref(layoutInfo, "layoutInfo")? };
        if out.r#type != MIMI_TYPE_LAYOUT_INFO {
            return Err(Error::of(
                "layoutInfo",
                "type",
                format!("layoutInfo.type is {}, not MIMI_TYPE_LAYOUT_INFO", out.r#type),
            ));
        }
        let (ui, id) = crate::node(node)?;
        let style = ui.style(id).unwrap_or_default();
        // The table's way out (mitsuami-calls' `layout`), the same struct.
        // A value C has no name for (a share of the window, which only a
        // host's Rust can set) is given as auto.
        let laid = mitsuami_calls::layout::laid(&style);
        let mut info = unsafe { std::ptr::read((&raw const laid.info).cast::<MimiLayoutInfo>()) };
        info.next = out.next;
        // Not `gap`, which is both gaps, nor the tracks, which aren't here.
        info.mask =
            layout::ALL_BITS & !(MIMI_LAYOUT_GAP_BIT | MIMI_LAYOUT_GRID_ROWS_BIT | MIMI_LAYOUT_GRID_COLUMNS_BIT);
        info.gridRows = std::ptr::null();
        info.gridColumns = std::ptr::null();
        *out = info;
        Ok(())
    })
}

/// A grid's tracks, by the two-call idiom: its rows' with
/// `MIMI_LAYOUT_GRID_ROWS_BIT`, its columns' with
/// `MIMI_LAYOUT_GRID_COLUMNS_BIT`, as `mimiSetLayout` takes them. None for
/// a node that isn't a grid. A track of one size has it as both its least
/// and its most.
///
/// # Safety
/// `trackCountOutput` is valid for a write; `tracks` holds
/// `trackCapacityInput` tracks.
///
/// @gets mimiSetLayout
/// @errors node SIZE_INSUFFICIENT
/// @param tracks optional len=trackCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetGridTracks(
    node: MimiNode,
    axis: MimiLayoutFlags,
    trackCapacityInput: u32,
    trackCountOutput: *mut u32,
    tracks: *mut MimiTrack,
) -> MimiResult {
    api("mimiGetGridTracks", &[("node", node.0)], || {
        kinds::node("mimiGetGridTracks", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let style = ui.style(id).unwrap_or_default();
        let of = match axis {
            MIMI_LAYOUT_GRID_ROWS_BIT => &style.grid_template_rows,
            MIMI_LAYOUT_GRID_COLUMNS_BIT => &style.grid_template_columns,
            other => {
                return Err(Error::of(
                    "axis",
                    "one",
                    format!("axis is {other:#x}: MIMI_LAYOUT_GRID_ROWS_BIT or MIMI_LAYOUT_GRID_COLUMNS_BIT"),
                ));
            }
        };
        // The table's way out; a track C has no name for is auto.
        let auto = MimiLength { unit: MIMI_LENGTH_UNIT_AUTO, value: 0.0 };
        let all: Vec<MimiTrack> = of
            .iter()
            .map(|t| match mitsuami_calls::layout::track_value(t) {
                Ok(t) => unsafe { std::ptr::read((&raw const t).cast::<MimiTrack>()) },
                Err(_) => MimiTrack { min: auto, max: auto },
            })
            .collect();
        unsafe { write_array(&all, trackCapacityInput, trackCountOutput, tracks) }
    })
}

/// How many suggestions a field has, as `mimiSetSuggestions` set them:
/// `mimiGetSuggestionTitle` and `mimiGetSuggestionDetail` read each.
///
/// # Safety
/// `suggestionCount` is valid for writes.
///
/// @gets mimiSetSuggestions
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetSuggestionCount(node: MimiNode, suggestionCount: *mut u32) -> MimiResult {
    api("mimiGetSuggestionCount", &[("node", node.0)], || {
        kinds::node("mimiGetSuggestionCount", "node", node)?;
        let count = unsafe { out_ref(suggestionCount, "suggestionCount")? };
        *count = 0;
        *count = u32::try_from(suggestions(node, usize::MAX)?.0)
            .map_err(|_| Error::new(MIMI_ERROR_RUNTIME_FAILURE, "internal", "too many"))?;
        Ok(())
    })
}

/// The title of a field's suggestion `index`, by the two-call idiom (§8).
/// `index` past the last is `VALIDATION_FAILURE`.
///
/// # Safety
/// `titleCountOutput` is valid for writes; `title` holds
/// `titleCapacityInput` bytes.
///
/// @gets mimiSetSuggestions
/// @errors node SIZE_INSUFFICIENT
/// @param title optional len=titleCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetSuggestionTitle(
    node: MimiNode,
    index: u32,
    titleCapacityInput: u32,
    titleCountOutput: *mut u32,
    title: *mut c_char,
) -> MimiResult {
    api("mimiGetSuggestionTitle", &[("node", node.0)], || {
        kinds::node("mimiGetSuggestionTitle", "node", node)?;
        unsafe { *out_ref(titleCountOutput, "titleCountOutput")? = 0 };
        let one = suggestion(node, index)?;
        unsafe { write_string(&one.title, titleCapacityInput, titleCountOutput, title) }
    })
}

/// The detail of a field's suggestion `index`, by the two-call idiom
/// (§8): a suggestion without one has an empty one. `index` past the last
/// is `VALIDATION_FAILURE`.
///
/// # Safety
/// `detailCountOutput` is valid for writes; `detail` holds
/// `detailCapacityInput` bytes.
///
/// @gets mimiSetSuggestions
/// @errors node SIZE_INSUFFICIENT
/// @param detail optional len=detailCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetSuggestionDetail(
    node: MimiNode,
    index: u32,
    detailCapacityInput: u32,
    detailCountOutput: *mut u32,
    detail: *mut c_char,
) -> MimiResult {
    api("mimiGetSuggestionDetail", &[("node", node.0)], || {
        kinds::node("mimiGetSuggestionDetail", "node", node)?;
        unsafe { *out_ref(detailCountOutput, "detailCountOutput")? = 0 };
        let one = suggestion(node, index)?;
        unsafe { write_string(one.detail.as_deref().unwrap_or(""), detailCapacityInput, detailCountOutput, detail) }
    })
}

/// How many suggestions a field has, and the one at `index` if there's
/// one: copied alone.
fn suggestions(node: MimiNode, index: usize) -> Result<(usize, Option<Suggestion>)> {
    let (ui, id) = crate::node(node)?;
    Ok(with_props(&ui, id, |props| {
        let all = props.iter().find_map(|p| match p {
            Prop::Suggestions(all) => Some(all),
            _ => None,
        });
        (all.map_or(0, Vec::len), all.and_then(|a| a.get(index)).cloned())
    }))
}

/// A field's suggestion `index`, or why there's none.
fn suggestion(node: MimiNode, index: u32) -> Result<Suggestion> {
    match suggestions(node, index as usize)? {
        (_, Some(one)) => Ok(one),
        (count, None) => {
            Err(Error::of("index", "range", format!("index is {index}, and the field has {count} suggestions")))
        }
    }
}

/// A shortcut as the API has it.
fn shortcut_of(shortcut: &Shortcut) -> MimiShortcut {
    let (key, character) = match shortcut.key {
        Key::Char(c) => (MIMI_KEY_CHARACTER, u32::from(c)),
        Key::Enter => (MIMI_KEY_ENTER, 0),
        Key::Escape => (MIMI_KEY_ESCAPE, 0),
        Key::Tab => (MIMI_KEY_TAB, 0),
        Key::Backspace => (MIMI_KEY_BACKSPACE, 0),
        Key::Delete => (MIMI_KEY_DELETE, 0),
        Key::Up => (MIMI_KEY_UP, 0),
        Key::Down => (MIMI_KEY_DOWN, 0),
        Key::Left => (MIMI_KEY_LEFT, 0),
        Key::Right => (MIMI_KEY_RIGHT, 0),
        Key::Home => (MIMI_KEY_HOME, 0),
        Key::End => (MIMI_KEY_END, 0),
        Key::PageUp => (MIMI_KEY_PAGE_UP, 0),
        Key::PageDown => (MIMI_KEY_PAGE_DOWN, 0),
        Key::F(n) => (MIMI_KEY_FUNCTION, u32::from(n)),
    };
    let bit = |on: bool, bit: MimiShortcutModifierFlags| if on { bit } else { 0 };
    MimiShortcut {
        key,
        character,
        modifiers: bit(shortcut.primary, MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT)
            | bit(shortcut.shift, MIMI_SHORTCUT_MODIFIER_SHIFT_BIT)
            | bit(shortcut.alt, MIMI_SHORTCUT_MODIFIER_ALT_BIT),
    }
}

/// The keys a node takes, as `mimiSetKeys` set them, by the two-call
/// idiom.
///
/// # Safety
/// `keyCountOutput` is valid for a write; `keys` holds `keyCapacityInput`
/// shortcuts.
///
/// @gets mimiSetKeys
/// @errors node SIZE_INSUFFICIENT
/// @param keys optional len=keyCapacityInput
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetKeys(
    node: MimiNode,
    keyCapacityInput: u32,
    keyCountOutput: *mut u32,
    keys: *mut MimiShortcut,
) -> MimiResult {
    api("mimiGetKeys", &[("node", node.0)], || {
        kinds::node("mimiGetKeys", "node", node)?;
        let (ui, id) = crate::node(node)?;
        let all: Vec<MimiShortcut> =
            with_props(&ui, id, |props| find_prop!(props, Keys)).unwrap_or_default().iter().map(shortcut_of).collect();
        unsafe { write_array(&all, keyCapacityInput, keyCountOutput, keys) }
    })
}

/// The role `mimiSetA11yRole` gave a node: `MIMI_A11Y_ROLE_DEFAULT` for
/// one that has its kind's own.
///
/// # Safety
/// `role` is valid for a write.
///
/// @gets mimiSetA11yRole
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetA11yRole(node: MimiNode, role: *mut MimiA11yRole) -> MimiResult {
    api("mimiGetA11yRole", &[("node", node.0)], || {
        kinds::node("mimiGetA11yRole", "node", node)?;
        let out = unsafe { out_ref(role, "role")? };
        let (ui, id) = crate::node(node)?;
        *out = ui.a11y(id).and_then(|a| a.role).map_or(MIMI_A11Y_ROLE_DEFAULT, props::a11y_role_of);
        Ok(())
    })
}

/// The node `mimiSetA11yLabelledBy` named as a node's label:
/// `MIMI_NULL_HANDLE` for none, or once that node is gone.
///
/// # Safety
/// `label` is valid for a write.
///
/// @gets mimiSetA11yLabelledBy
/// @errors node
#[unsafe(no_mangle)]
pub unsafe extern "C" fn mimiGetA11yLabelledBy(node: MimiNode, label: *mut MimiNode) -> MimiResult {
    api("mimiGetA11yLabelledBy", &[("node", node.0)], || {
        kinds::node("mimiGetA11yLabelledBy", "node", node)?;
        let out = unsafe { out_ref(label, "label")? };
        let (ui, id) = crate::node(node)?;
        let by = ui.a11y(id).and_then(|a| a.labelled_by).filter(|by| ui.exists(*by));
        *out = by.map_or(MimiNode::NULL, MimiNode::from);
        Ok(())
    })
}
