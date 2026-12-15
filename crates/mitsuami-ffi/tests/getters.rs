//! A node's properties are read back as they were set, and as the user
//! changed them since: a getter per setter. One never set has its
//! default, by its kind, and says it has none of its own; one a kind
//! doesn't take is refused, as setting it is.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

use mitsuami::core::{NodeId, Ui, View};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

mitsuami_ffi::extensions![];

thread_local! {
    static HEARD: RefCell<Vec<i32>> = const { RefCell::new(Vec::new()) };
}

unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    HEARD.with(|h| h.borrow_mut().push(unsafe { (*event).r#type }));
}

/// The instance, attached to the test's `Ui`, destroyed with the test.
struct Instance(MimiInstance);

impl Instance {
    fn attach(ui: &Ui) -> Instance {
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: std::ptr::null(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.Test".as_ptr(),
                name: c"Test".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: 0,
            enabledExtensionNames: std::ptr::null(),
            pfnEventCallback: Some(on_event),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS);
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        Instance(instance)
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        assert_eq!(mimiDestroyInstance(self.0), MIMI_SUCCESS);
    }
}

struct Adopt(MimiNode);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        self.0.id()
    }
}

fn make(instance: &Instance, kind: MimiNodeKind, parent: MimiNode, text: &CStr) -> MimiNode {
    let info = MimiNodeCreateInfo {
        r#type: MIMI_TYPE_NODE_CREATE_INFO,
        next: std::ptr::null(),
        flags: 0,
        kind,
        parent,
        userData: std::ptr::null_mut(),
        text: if text.is_empty() { std::ptr::null() } else { text.as_ptr() },
    };
    let mut node = MimiNode::NULL;
    assert_eq!(unsafe { mimiCreateNode(instance.0, &info, &mut node) }, MIMI_SUCCESS);
    node
}

/// A text property, by the two calls: its result, and the text.
fn text(node: MimiNode, property: MimiTextProperty) -> (MimiResult, String) {
    let mut count = 0;
    let result = unsafe { mimiGetTextProperty(node, property, 0, &mut count, std::ptr::null_mut()) };
    if result != MIMI_SUCCESS {
        return (result, String::new());
    }
    let mut buffer = vec![0 as c_char; count as usize];
    let result = unsafe { mimiGetTextProperty(node, property, count, &mut count, buffer.as_mut_ptr()) };
    (result, unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().into())
}

fn set_text(node: MimiNode, property: MimiTextProperty, value: &str) {
    let value = CString::new(value).unwrap();
    assert_eq!(unsafe { mimiSetTextProperty(node, property, value.as_ptr()) }, MIMI_SUCCESS);
}

/// A bool property: its result, whether the node has its own, its value.
fn flag(node: MimiNode, property: MimiBoolProperty) -> (MimiResult, bool, bool) {
    let (mut set, mut value) = (MIMI_TRUE + 7, MIMI_TRUE + 7);
    let result = unsafe { mimiGetBoolProperty(node, property, &mut set, &mut value) };
    (result, set == MIMI_TRUE, value == MIMI_TRUE)
}

fn number(node: MimiNode, property: MimiNumberProperty) -> (MimiResult, bool, f64) {
    let (mut set, mut value) = (MIMI_FALSE, f64::NAN);
    let result = unsafe { mimiGetNumberProperty(node, property, &mut set, &mut value) };
    (result, set == MIMI_TRUE, value)
}

fn choice(node: MimiNode, property: MimiEnumProperty) -> (MimiResult, bool, i32) {
    let (mut set, mut value) = (MIMI_FALSE, -7);
    let result = unsafe { mimiGetEnumProperty(node, property, &mut set, &mut value) };
    (result, set == MIMI_TRUE, value)
}

fn index(node: MimiNode) -> (MimiResult, bool, i32) {
    let (mut set, mut value) = (MIMI_FALSE, -7);
    let result = unsafe { mimiGetIndexProperty(node, MIMI_INDEX_PROPERTY_SELECTED, &mut set, &mut value) };
    (result, set == MIMI_TRUE, value)
}

/// A strings property, each asked for in turn.
fn strings(node: MimiNode, property: MimiStringsProperty) -> (MimiResult, Vec<String>) {
    let (mut count, mut size) = (0, 0);
    let result =
        unsafe { mimiGetStringsProperty(node, property, u32::MAX, &mut count, 0, &mut size, std::ptr::null_mut()) };
    assert_eq!(size, 0, "past the last, only the count");
    let mut values = Vec::new();
    let all = count;
    for i in 0..all {
        assert_eq!(
            unsafe { mimiGetStringsProperty(node, property, i, &mut count, 0, &mut size, std::ptr::null_mut()) },
            MIMI_SUCCESS
        );
        let mut buffer = vec![0 as c_char; size as usize];
        assert_eq!(
            unsafe { mimiGetStringsProperty(node, property, i, &mut count, size, &mut size, buffer.as_mut_ptr()) },
            MIMI_SUCCESS
        );
        values.push(unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().into());
    }
    (result, values)
}

#[mitsuami_test::test]
async fn props_read_back_what_was_set_and_what_the_user_changed(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, MimiNode::NULL, c"");
    let button = make(&instance, MIMI_NODE_KIND_BUTTON, column, c"Save");
    let field = make(&instance, MIMI_NODE_KIND_TEXT_INPUT, column, c"");
    let checkbox = make(&instance, MIMI_NODE_KIND_CHECKBOX, column, c"Bare");
    set_text(field, MIMI_TEXT_PROPERTY_A11Y_LABEL, "Name");
    app.mount(move || Adopt(column));
    app.settle().await;

    // Texts: the create info's, a setter's, and none.
    assert_eq!(text(button, MIMI_TEXT_PROPERTY_LABEL), (MIMI_SUCCESS, "Save".into()));
    set_text(button, MIMI_TEXT_PROPERTY_LABEL, "Save all");
    assert_eq!(text(button, MIMI_TEXT_PROPERTY_LABEL), (MIMI_SUCCESS, "Save all".into()));
    assert_eq!(text(button, MIMI_TEXT_PROPERTY_TOOLTIP), (MIMI_SUCCESS, String::new()));
    // What any node has, that isn't a prop.
    assert_eq!(text(field, MIMI_TEXT_PROPERTY_A11Y_LABEL), (MIMI_SUCCESS, "Name".into()));
    assert_eq!(text(field, MIMI_TEXT_PROPERTY_TEST_ID), (MIMI_SUCCESS, String::new()));
    set_text(field, MIMI_TEXT_PROPERTY_TEST_ID, "name-field");
    assert_eq!(text(field, MIMI_TEXT_PROPERTY_TEST_ID), (MIMI_SUCCESS, "name-field".into()));
    // The two calls: the size with its NUL, then the text; too small is said.
    let (mut count, mut small) = (0, [0 as c_char; 3]);
    assert_eq!(
        unsafe { mimiGetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, 0, &mut count, std::ptr::null_mut()) },
        MIMI_SUCCESS
    );
    assert_eq!(count, 9);
    assert_eq!(
        unsafe { mimiGetTextProperty(button, MIMI_TEXT_PROPERTY_LABEL, 3, &mut count, small.as_mut_ptr()) },
        MIMI_ERROR_SIZE_INSUFFICIENT
    );
    // What a kind doesn't take is refused, as setting it is.
    assert_eq!(text(button, MIMI_TEXT_PROPERTY_PLACEHOLDER).0, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(text(button, 999).0, MIMI_ERROR_VALIDATION_FAILURE);

    // What the user types is the field's value.
    assert_eq!(text(field, MIMI_TEXT_PROPERTY_VALUE), (MIMI_SUCCESS, String::new()));
    app.get_by_role(Role::TextField, "Name").fill("Ana").await;
    assert_eq!(text(field, MIMI_TEXT_PROPERTY_VALUE), (MIMI_SUCCESS, "Ana".into()));

    // Flags: one never set has its default, and says it has none of its
    // own; set, it has.
    assert_eq!(flag(button, MIMI_BOOL_PROPERTY_ENABLED), (MIMI_SUCCESS, false, true));
    assert_eq!(mimiSetBoolProperty(button, MIMI_BOOL_PROPERTY_ENABLED, MIMI_FALSE), MIMI_SUCCESS);
    assert_eq!(flag(button, MIMI_BOOL_PROPERTY_ENABLED), (MIMI_SUCCESS, true, false));
    assert_eq!(flag(checkbox, MIMI_BOOL_PROPERTY_CHECKED), (MIMI_SUCCESS, false, false));
    // The user's tick.
    app.get_by_role(Role::Checkbox, "Bare").click().await;
    assert_eq!(flag(checkbox, MIMI_BOOL_PROPERTY_CHECKED), (MIMI_SUCCESS, true, true));
    // Not props: hidden from assistive technology, reporting its size.
    assert_eq!(flag(button, MIMI_BOOL_PROPERTY_A11Y_HIDDEN), (MIMI_SUCCESS, false, false));
    assert_eq!(mimiSetBoolProperty(button, MIMI_BOOL_PROPERTY_A11Y_HIDDEN, MIMI_TRUE), MIMI_SUCCESS);
    assert_eq!(flag(button, MIMI_BOOL_PROPERTY_A11Y_HIDDEN), (MIMI_SUCCESS, true, true));
    assert_eq!(mimiSetBoolProperty(column, MIMI_BOOL_PROPERTY_REPORTS_SIZE, MIMI_TRUE), MIMI_SUCCESS);
    assert_eq!(flag(column, MIMI_BOOL_PROPERTY_REPORTS_SIZE), (MIMI_SUCCESS, true, true));
    assert_eq!(flag(button, MIMI_BOOL_PROPERTY_CHECKED).0, MIMI_ERROR_VALIDATION_FAILURE);
    // `set` is the app's to leave out.
    let mut value = MIMI_TRUE;
    assert_eq!(
        unsafe { mimiGetBoolProperty(button, MIMI_BOOL_PROPERTY_ENABLED, std::ptr::null_mut(), &mut value) },
        MIMI_SUCCESS
    );
    assert_eq!(value, MIMI_FALSE);
    assert_eq!(
        unsafe { mimiGetBoolProperty(button, MIMI_BOOL_PROPERTY_ENABLED, std::ptr::null_mut(), std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    // A node that's gone has no properties.
    assert_eq!(mimiDestroyNode(checkbox), MIMI_SUCCESS);
    assert_eq!(flag(checkbox, MIMI_BOOL_PROPERTY_CHECKED).0, MIMI_ERROR_HANDLE_INVALID);
}

#[mitsuami_test::test]
async fn numbers_choices_colours_and_lists_read_back(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, MimiNode::NULL, c"");
    let label = make(&instance, MIMI_NODE_KIND_TEXT, column, c"Total");
    let area = make(&instance, MIMI_NODE_KIND_TEXT_AREA, column, c"");
    let slider = make(&instance, MIMI_NODE_KIND_SLIDER, column, c"");
    let progress = make(&instance, MIMI_NODE_KIND_PROGRESS, column, c"");
    let select = make(&instance, MIMI_NODE_KIND_SELECT, column, c"");
    app.mount(move || Adopt(column));
    app.settle().await;

    // Numbers, each with its default: a text area's three lines, a bar
    // that doesn't know yet.
    // (The library makes a text area with its lines set: `set` says the
    // node has a value, whoever gave it.)
    assert_eq!(number(area, MIMI_NUMBER_PROPERTY_LINES).2, 3.0);
    assert_eq!(mimiSetNumberProperty(area, MIMI_NUMBER_PROPERTY_LINES, 5.0), MIMI_SUCCESS);
    assert_eq!(number(area, MIMI_NUMBER_PROPERTY_LINES), (MIMI_SUCCESS, true, 5.0));
    assert_eq!(number(progress, MIMI_NUMBER_PROPERTY_PROGRESS).2, -1.0);
    assert_eq!(mimiSetNumberProperty(progress, MIMI_NUMBER_PROPERTY_PROGRESS, 0.25), MIMI_SUCCESS);
    assert_eq!(number(progress, MIMI_NUMBER_PROPERTY_PROGRESS), (MIMI_SUCCESS, true, 0.25));
    assert_eq!(mimiSetNumberProperty(progress, MIMI_NUMBER_PROPERTY_PROGRESS, -1.0), MIMI_SUCCESS);
    assert_eq!(number(progress, MIMI_NUMBER_PROPERTY_PROGRESS), (MIMI_SUCCESS, true, -1.0));
    // No lines' limit is 0, as it's set.
    assert_eq!(number(label, MIMI_NUMBER_PROPERTY_MAX_LINES).2, 0.0);
    assert_eq!(mimiSetNumberProperty(label, MIMI_NUMBER_PROPERTY_MAX_LINES, 2.0), MIMI_SUCCESS);
    assert_eq!(number(label, MIMI_NUMBER_PROPERTY_MAX_LINES), (MIMI_SUCCESS, true, 2.0));
    assert_eq!(number(label, MIMI_NUMBER_PROPERTY_PROGRESS).0, MIMI_ERROR_VALIDATION_FAILURE);

    // A slider's range and its value.
    let range = |node: MimiNode| {
        let (mut set, mut min, mut max, mut step) = (MIMI_FALSE, f64::NAN, f64::NAN, f64::NAN);
        let result = unsafe { mimiGetNumberRange(node, &mut set, &mut min, &mut max, &mut step) };
        (result, set == MIMI_TRUE, min, max, step)
    };
    assert_eq!(range(slider).0, MIMI_SUCCESS);
    assert_eq!(mimiSetNumberRange(slider, 0.0, 10.0, 2.0), MIMI_SUCCESS);
    assert_eq!(range(slider), (MIMI_SUCCESS, true, 0.0, 10.0, 2.0));
    assert_eq!(mimiSetNumberProperty(slider, MIMI_NUMBER_PROPERTY_VALUE, 4.0), MIMI_SUCCESS);
    assert_eq!(number(slider, MIMI_NUMBER_PROPERTY_VALUE), (MIMI_SUCCESS, true, 4.0));
    assert_eq!(range(label).0, MIMI_ERROR_VALIDATION_FAILURE);
    // A value past the range reads back as the platform shows it: at the
    // range's end, whether the value or the range came first.
    assert_eq!(mimiSetNumberProperty(slider, MIMI_NUMBER_PROPERTY_VALUE, 50.0), MIMI_SUCCESS);
    assert_eq!(number(slider, MIMI_NUMBER_PROPERTY_VALUE), (MIMI_SUCCESS, true, 10.0));
    let input = make(&instance, MIMI_NODE_KIND_NUMBER_INPUT, column, c"");
    assert_eq!(mimiSetNumberProperty(input, MIMI_NUMBER_PROPERTY_VALUE, 50.0), MIMI_SUCCESS);
    assert_eq!(mimiSetNumberRange(input, 0.0, 10.0, 1.0), MIMI_SUCCESS);
    assert_eq!(number(input, MIMI_NUMBER_PROPERTY_VALUE), (MIMI_SUCCESS, true, 10.0));
    assert_eq!(mimiSetNumberRange(input, 20.0, 30.0, 1.0), MIMI_SUCCESS);
    assert_eq!(number(input, MIMI_NUMBER_PROPERTY_VALUE), (MIMI_SUCCESS, true, 20.0));

    // A choice of the enum its property names.
    assert_eq!(choice(label, MIMI_ENUM_PROPERTY_TEXT_STYLE).2, MIMI_TEXT_STYLE_BODY);
    assert_eq!(mimiSetEnumProperty(label, MIMI_ENUM_PROPERTY_TEXT_STYLE, MIMI_TEXT_STYLE_CAPTION), MIMI_SUCCESS);
    assert_eq!(choice(label, MIMI_ENUM_PROPERTY_TEXT_STYLE), (MIMI_SUCCESS, true, MIMI_TEXT_STYLE_CAPTION));
    // Alignment and direction are the node's style, not props.
    assert_eq!(choice(label, MIMI_ENUM_PROPERTY_TEXT_ALIGN).2, MIMI_TEXT_ALIGN_START);
    assert_eq!(mimiSetEnumProperty(label, MIMI_ENUM_PROPERTY_TEXT_ALIGN, MIMI_TEXT_ALIGN_END), MIMI_SUCCESS);
    assert_eq!(choice(label, MIMI_ENUM_PROPERTY_TEXT_ALIGN), (MIMI_SUCCESS, true, MIMI_TEXT_ALIGN_END));
    assert_eq!(mimiSetEnumProperty(label, MIMI_ENUM_PROPERTY_TEXT_DIRECTION, MIMI_TEXT_DIRECTION_RTL), MIMI_SUCCESS);
    assert_eq!(choice(label, MIMI_ENUM_PROPERTY_TEXT_DIRECTION), (MIMI_SUCCESS, true, MIMI_TEXT_DIRECTION_RTL));
    assert_eq!(choice(label, MIMI_ENUM_PROPERTY_BUTTON_ROLE).0, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(choice(label, 999).0, MIMI_ERROR_VALIDATION_FAILURE);

    // A colour: the platform's until one is set.
    let colour = |node: MimiNode| {
        let mut set = MIMI_FALSE;
        let mut value = MimiColor { semantic: 77, r: 7, g: 7, b: 7, a: 7 };
        let result = unsafe { mimiGetColorProperty(node, MIMI_COLOR_PROPERTY_TEXT, &mut set, &mut value) };
        (result, set == MIMI_TRUE, value.semantic, [value.r, value.g, value.b, value.a])
    };
    assert_eq!(colour(label), (MIMI_SUCCESS, false, MIMI_SEMANTIC_COLOR_NONE, [0; 4]));
    let error = MimiColor { semantic: MIMI_SEMANTIC_COLOR_ERROR, r: 0, g: 0, b: 0, a: 0 };
    assert_eq!(mimiSetColorProperty(label, MIMI_COLOR_PROPERTY_TEXT, error), MIMI_SUCCESS);
    assert_eq!(colour(label), (MIMI_SUCCESS, true, MIMI_SEMANTIC_COLOR_ERROR, [0; 4]));
    let teal = MimiColor { semantic: MIMI_SEMANTIC_COLOR_NONE, r: 0, g: 128, b: 128, a: 255 };
    assert_eq!(mimiSetColorProperty(label, MIMI_COLOR_PROPERTY_TEXT, teal), MIMI_SUCCESS);
    assert_eq!(colour(label), (MIMI_SUCCESS, true, MIMI_SEMANTIC_COLOR_NONE, [0, 128, 128, 255]));

    // A list of strings, one at a time, and the index chosen in it: a
    // select always has one chosen, so its default is the first.
    assert_eq!(strings(select, MIMI_STRINGS_PROPERTY_OPTIONS), (MIMI_SUCCESS, Vec::new()));
    assert_eq!(index(select).2, 0);
    let options = [c"Small".as_ptr(), c"Medium".as_ptr(), c"Large".as_ptr()];
    assert_eq!(
        unsafe { mimiSetStringsProperty(select, MIMI_STRINGS_PROPERTY_OPTIONS, 3, options.as_ptr()) },
        MIMI_SUCCESS
    );
    assert_eq!(
        strings(select, MIMI_STRINGS_PROPERTY_OPTIONS),
        (MIMI_SUCCESS, vec!["Small".to_string(), "Medium".into(), "Large".into()])
    );
    assert_eq!(mimiSetIndexProperty(select, MIMI_INDEX_PROPERTY_SELECTED, 2), MIMI_SUCCESS);
    assert_eq!(index(select), (MIMI_SUCCESS, true, 2));
    assert_eq!(strings(label, MIMI_STRINGS_PROPERTY_OPTIONS).0, MIMI_ERROR_VALIDATION_FAILURE);
    assert_eq!(index(label).0, MIMI_ERROR_VALIDATION_FAILURE);
}

/// What isn't a property is read back too: a node's layout, as a struct
/// that goes back to `mimiSetLayout` as it is; a grid's tracks; a search
/// field's suggestions; the keys a node takes; and what it is, and is
/// labelled by, to assistive technology.
#[mitsuami_test::test]
async fn layout_keys_suggestions_and_roles_read_back(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let column = make(&instance, MIMI_NODE_KIND_CONTAINER, MimiNode::NULL, c"");
    let label = make(&instance, MIMI_NODE_KIND_TEXT, column, c"Name");
    let search = make(&instance, MIMI_NODE_KIND_SEARCH_INPUT, column, c"");
    let blank = || MimiLayoutInfo { r#type: MIMI_TYPE_LAYOUT_INFO, ..unsafe { std::mem::zeroed() } };
    let points = |value: f32| MimiLength { unit: MIMI_LENGTH_UNIT_POINTS, value };
    let layout_of = |node: MimiNode| {
        let mut layout = blank();
        assert_eq!(unsafe { mimiGetLayout(node, &mut layout) }, MIMI_SUCCESS);
        layout
    };

    // As a node starts: a column that shrinks, with nothing set.
    let start = layout_of(label);
    assert_eq!((start.direction, start.grow, start.shrink), (MIMI_LAYOUT_DIRECTION_COLUMN, 0.0, 1.0));
    assert_eq!((start.width.unit, start.hidden), (MIMI_LENGTH_UNIT_AUTO, MIMI_FALSE));

    // What was set, each in its field.
    let mut set = blank();
    set.mask = MIMI_LAYOUT_DIRECTION_BIT
        | MIMI_LAYOUT_GAP_BIT
        | MIMI_LAYOUT_WIDTH_BIT
        | MIMI_LAYOUT_GROW_BIT
        | MIMI_LAYOUT_ALIGN_ITEMS_BIT
        | MIMI_LAYOUT_POSITION_BIT
        | MIMI_LAYOUT_HIDDEN_BIT
        | MIMI_LAYOUT_ASPECT_RATIO_BIT;
    set.direction = MIMI_LAYOUT_DIRECTION_ROW;
    set.gap = MimiLength { unit: MIMI_LENGTH_UNIT_SPACING, value: MIMI_SPACING_MD as f32 };
    set.width = MimiLength { unit: MIMI_LENGTH_UNIT_PERCENT, value: 50.0 };
    set.grow = 2.0;
    set.alignItems = MIMI_ALIGN_STRETCH;
    set.position = MIMI_POSITION_ABSOLUTE;
    set.inset.top = points(4.0);
    set.hidden = MIMI_TRUE;
    set.aspectRatio = 1.5;
    assert_eq!(unsafe { mimiSetLayout(column, &set) }, MIMI_SUCCESS);
    let got = layout_of(column);
    assert_eq!(got.direction, MIMI_LAYOUT_DIRECTION_ROW);
    assert_eq!((got.rowGap.unit, got.rowGap.value), (MIMI_LENGTH_UNIT_SPACING, MIMI_SPACING_MD as f32));
    assert_eq!((got.columnGap.unit, got.columnGap.value), (MIMI_LENGTH_UNIT_SPACING, MIMI_SPACING_MD as f32));
    assert_eq!((got.width.unit, got.width.value), (MIMI_LENGTH_UNIT_PERCENT, 50.0));
    assert_eq!((got.grow, got.alignItems, got.position), (2.0, MIMI_ALIGN_STRETCH, MIMI_POSITION_ABSOLUTE));
    assert_eq!((got.inset.top.unit, got.inset.top.value), (MIMI_LENGTH_UNIT_POINTS, 4.0));
    assert_eq!((got.hidden, got.aspectRatio), (MIMI_TRUE, 1.5));
    // It goes back as it is: its mask names what it has, and not the
    // tracks it only counts.
    assert_eq!(got.mask & (MIMI_LAYOUT_GRID_ROWS_BIT | MIMI_LAYOUT_GRID_COLUMNS_BIT | MIMI_LAYOUT_GAP_BIT), 0);
    assert_eq!(unsafe { mimiSetLayout(label, &got) }, MIMI_SUCCESS);
    let copied = layout_of(label);
    assert_eq!((copied.direction, copied.grow, copied.hidden), (MIMI_LAYOUT_DIRECTION_ROW, 2.0, MIMI_TRUE));
    // A reversed direction reads back as itself, not its axis.
    for reversed in [MIMI_LAYOUT_DIRECTION_ROW_REVERSE, MIMI_LAYOUT_DIRECTION_COLUMN_REVERSE] {
        let set = MimiLayoutInfo { mask: MIMI_LAYOUT_DIRECTION_BIT, direction: reversed, ..blank() };
        assert_eq!(unsafe { mimiSetLayout(label, &set) }, MIMI_SUCCESS);
        assert_eq!(layout_of(label).direction, reversed);
    }
    // The struct is the app's, its type set.
    let mut untyped: MimiLayoutInfo = unsafe { std::mem::zeroed() };
    assert_eq!(unsafe { mimiGetLayout(column, &mut untyped) }, MIMI_ERROR_VALIDATION_FAILURE);

    // A grid's tracks: counted in the layout, given by their own call.
    let tracks_of = |node: MimiNode, axis| {
        let mut count = 0;
        assert_eq!(unsafe { mimiGetGridTracks(node, axis, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut tracks = vec![MimiTrack { min: points(0.0), max: points(0.0) }; count as usize];
        assert_eq!(unsafe { mimiGetGridTracks(node, axis, count, &mut count, tracks.as_mut_ptr()) }, MIMI_SUCCESS);
        tracks.iter().map(|t| (t.min.unit, t.min.value, t.max.unit, t.max.value)).collect::<Vec<_>>()
    };
    assert!(tracks_of(column, MIMI_LAYOUT_GRID_COLUMNS_BIT).is_empty());
    let fr = MimiLength { unit: MIMI_LENGTH_UNIT_FR, value: 1.0 };
    let columns = [MimiTrack { min: points(80.0), max: points(80.0) }, MimiTrack { min: points(40.0), max: fr }];
    let mut grid = blank();
    (grid.mask, grid.gridColumnCount, grid.gridColumns) = (MIMI_LAYOUT_GRID_COLUMNS_BIT, 2, columns.as_ptr());
    assert_eq!(unsafe { mimiSetLayout(column, &grid) }, MIMI_SUCCESS);
    let got = layout_of(column);
    assert_eq!((got.gridColumnCount, got.gridRowCount), (2, 0));
    assert!(got.gridColumns.is_null());
    assert_eq!(
        tracks_of(column, MIMI_LAYOUT_GRID_COLUMNS_BIT),
        [
            (MIMI_LENGTH_UNIT_POINTS, 80.0, MIMI_LENGTH_UNIT_POINTS, 80.0),
            (MIMI_LENGTH_UNIT_POINTS, 40.0, MIMI_LENGTH_UNIT_FR, 1.0)
        ]
    );
    let mut count = 0;
    assert_eq!(
        unsafe { mimiGetGridTracks(column, MIMI_LAYOUT_WIDTH_BIT, 0, &mut count, std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // A search field's suggestions: how many, then each one's title and
    // detail; one without a detail has an empty one.
    let count = || {
        let mut count = 99;
        assert_eq!(unsafe { mimiGetSuggestionCount(search, &mut count) }, MIMI_SUCCESS);
        count
    };
    type Get = unsafe extern "C" fn(MimiNode, u32, u32, *mut u32, *mut c_char) -> MimiResult;
    let read = |get: Get, index: u32| {
        let mut size = 0;
        assert_eq!(unsafe { get(search, index, 0, &mut size, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut text = vec![0 as c_char; size as usize];
        assert_eq!(unsafe { get(search, index, size, &mut size, text.as_mut_ptr()) }, MIMI_SUCCESS);
        unsafe { CStr::from_ptr(text.as_ptr()) }.to_string_lossy().into_owned()
    };
    assert_eq!(count(), 0);
    let mut size = 0;
    assert_eq!(
        unsafe { mimiGetSuggestionTitle(search, 0, 0, &mut size, std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );
    let (titles, details) = ([c"main".as_ptr(), c"develop".as_ptr()], [c"default branch".as_ptr(), c"".as_ptr()]);
    assert_eq!(unsafe { mimiSetSuggestions(search, 2, titles.as_ptr(), details.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(count(), 2);
    assert_eq!(read(mimiGetSuggestionTitle, 0), "main");
    assert_eq!(read(mimiGetSuggestionDetail, 0), "default branch");
    assert_eq!(read(mimiGetSuggestionTitle, 1), "develop");
    assert_eq!(read(mimiGetSuggestionDetail, 1), "");
    assert_eq!(
        unsafe { mimiGetSuggestionDetail(search, 2, 0, &mut size, std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE
    );

    // The keys a node takes.
    let keys_of = |node: MimiNode| {
        let mut count = 0;
        assert_eq!(unsafe { mimiGetKeys(node, 0, &mut count, std::ptr::null_mut()) }, MIMI_SUCCESS);
        let mut keys = vec![MimiShortcut { key: 0, character: 0, modifiers: 0 }; count as usize];
        assert_eq!(unsafe { mimiGetKeys(node, count, &mut count, keys.as_mut_ptr()) }, MIMI_SUCCESS);
        keys.iter().map(|k| (k.key, k.character, k.modifiers)).collect::<Vec<_>>()
    };
    assert!(keys_of(column).is_empty());
    let keys = [
        MimiShortcut { key: MIMI_KEY_CHARACTER, character: 'k' as u32, modifiers: MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT },
        MimiShortcut { key: MIMI_KEY_FUNCTION, character: 2, modifiers: MIMI_SHORTCUT_MODIFIER_SHIFT_BIT },
        MimiShortcut { key: MIMI_KEY_ENTER, character: 0, modifiers: 0 },
    ];
    assert_eq!(unsafe { mimiSetKeys(column, 3, keys.as_ptr()) }, MIMI_SUCCESS);
    assert_eq!(
        keys_of(column),
        [
            (MIMI_KEY_CHARACTER, 'k' as u32, MIMI_SHORTCUT_MODIFIER_PRIMARY_BIT),
            (MIMI_KEY_FUNCTION, 2, MIMI_SHORTCUT_MODIFIER_SHIFT_BIT),
            (MIMI_KEY_ENTER, 0, 0)
        ]
    );
    let mut count = 0;
    assert_eq!(
        unsafe { mimiGetKeys(label, 0, &mut count, std::ptr::null_mut()) },
        MIMI_ERROR_VALIDATION_FAILURE,
        "a text takes no keys"
    );

    // What a node is, and what labels it, to assistive technology.
    let mut role = -7;
    assert_eq!(unsafe { mimiGetA11yRole(column, &mut role) }, MIMI_SUCCESS);
    assert_eq!(role, MIMI_A11Y_ROLE_DEFAULT);
    assert_eq!(mimiSetA11yRole(column, MIMI_A11Y_ROLE_BUTTON), MIMI_SUCCESS);
    assert_eq!(unsafe { mimiGetA11yRole(column, &mut role) }, MIMI_SUCCESS);
    assert_eq!(role, MIMI_A11Y_ROLE_BUTTON);
    let mut by = column;
    assert_eq!(unsafe { mimiGetA11yLabelledBy(search, &mut by) }, MIMI_SUCCESS);
    assert_eq!(by, MimiNode::NULL);
    assert_eq!(mimiSetA11yLabelledBy(search, label), MIMI_SUCCESS);
    assert_eq!(unsafe { mimiGetA11yLabelledBy(search, &mut by) }, MIMI_SUCCESS);
    assert_eq!(by, label);
    // Its label gone, it has none.
    assert_eq!(mimiDestroyNode(label), MIMI_SUCCESS);
    assert_eq!(unsafe { mimiGetA11yLabelledBy(search, &mut by) }, MIMI_SUCCESS);
    assert_eq!(by, MimiNode::NULL);
}

/// Every property there is has its getter: one a setter learns and its
/// getter doesn't would fail here, not in an app.
#[mitsuami_test::test]
async fn every_property_has_its_getter(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let kinds = [
        MIMI_NODE_KIND_CONTAINER,
        MIMI_NODE_KIND_TEXT,
        MIMI_NODE_KIND_BUTTON,
        MIMI_NODE_KIND_TEXT_INPUT,
        MIMI_NODE_KIND_TEXT_AREA,
        MIMI_NODE_KIND_CHECKBOX,
        MIMI_NODE_KIND_SELECT,
        MIMI_NODE_KIND_SLIDER,
        MIMI_NODE_KIND_PROGRESS,
    ];
    let mine = [MIMI_SUCCESS, MIMI_ERROR_VALIDATION_FAILURE];
    for kind in kinds {
        let node = make(&instance, kind, MimiNode::NULL, c"");
        for property in 0..64 {
            assert!(mine.contains(&text(node, property).0), "text {property} on kind {kind}");
            assert!(mine.contains(&flag(node, property).0), "bool {property} on kind {kind}");
            assert!(mine.contains(&number(node, property).0), "number {property} on kind {kind}");
            assert!(mine.contains(&choice(node, property).0), "enum {property} on kind {kind}");
            assert!(mine.contains(&strings(node, property).0), "strings {property} on kind {kind}");
        }
    }
}

mitsuami_test::main!();
