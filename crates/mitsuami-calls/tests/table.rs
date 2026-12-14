//! The table read both ways: a prop carried to the C API and read back
//! from it is the prop it was.

use mitsuami_calls::table::{self, Carried};
use mitsuami_model::widget::{
    ButtonRole, ButtonStyle, Cursor, DocumentTabsStyle, FileLookup, FontWeight, HeaderEdge, ImageFit, InputPurpose,
    ListStyle, Orientation, Prop, SelectionMode, SystemCursor, TabsStyle, TextStyle, Truncation,
};
use mitsuami_model::{Color, Placement};

/// The prop a carried value sets, read back as mitsuami-ffi's setters do.
fn back(carried: &Carried) -> Option<Prop> {
    match carried.clone() {
        Carried::Text(property, value) => table::text_prop(property, value).ok(),
        Carried::Bool(property, value) => table::bool_prop(property, value).ok(),
        Carried::Number(property, value) => table::number_prop(property, value).ok(),
        Carried::Enum(property, value) => {
            table::enum_prop(property, value).map(|got| got.expect("a value of the enum"))
        }
        Carried::Color(property, value) => table::color_prop(property, value).ok(),
        Carried::Strings(property, value) => table::strings_prop(property, value).ok(),
        _ => None,
    }
}

#[test]
fn plain_props_come_back_as_they_went() {
    let props = [
        Prop::Text("hello".into()),
        Prop::Label("Name".into()),
        Prop::Title("Window".into()),
        Prop::Value("typed".into()),
        Prop::Placeholder("Search".into()),
        Prop::Tooltip("Saves it".into()),
        Prop::Icon("document-save".into()),
        Prop::Enabled(false),
        Prop::Checked(true),
        Prop::Header(true),
        Prop::Click(true),
        Prop::Hover(true),
        Prop::DoubleClick(true),
        Prop::Resizable(false),
        Prop::Number(4.5),
        Prop::TextColor(Color::Accent),
        Prop::Options(vec!["one".into(), "two".into()]),
        Prop::TabIcons(vec!["a".into()]),
    ];
    for prop in props {
        let carried = table::carried(&prop);
        assert_eq!(back(&carried).as_ref(), Some(&prop), "{prop:?} went as {carried:?}");
    }
}

#[test]
fn every_choice_comes_back_as_it_went() {
    let props = [
        TextStyle::Body,
        TextStyle::LargeTitle,
        TextStyle::Title,
        TextStyle::Headline,
        TextStyle::Callout,
        TextStyle::Caption,
        TextStyle::Monospace,
    ]
    .map(Prop::TextStyle)
    .into_iter()
    .chain([FontWeight::Regular, FontWeight::Medium, FontWeight::Semibold, FontWeight::Bold].map(Prop::FontWeight))
    .chain([Truncation::End, Truncation::Start, Truncation::Middle].map(Prop::Truncation))
    .chain([ButtonRole::Normal, ButtonRole::Default, ButtonRole::Cancel, ButtonRole::Destructive].map(Prop::ButtonRole))
    .chain(
        [ButtonStyle::Automatic, ButtonStyle::Bordered, ButtonStyle::Borderless, ButtonStyle::Prominent]
            .map(Prop::ButtonStyle),
    )
    .chain([InputPurpose::Text, InputPurpose::Email, InputPurpose::Url, InputPurpose::Phone].map(Prop::InputPurpose))
    .chain([Orientation::Horizontal, Orientation::Vertical].map(Prop::Orientation))
    .chain([TabsStyle::Automatic, TabsStyle::TabBar, TabsStyle::Navigation].map(Prop::TabsStyle))
    .chain(
        [
            DocumentTabsStyle::Automatic,
            DocumentTabsStyle::Strip,
            DocumentTabsStyle::Window,
            DocumentTabsStyle::TitleRow,
        ]
        .map(Prop::DocumentTabsStyle),
    )
    .chain([HeaderEdge::Automatic, HeaderEdge::Soft, HeaderEdge::Hard].map(Prop::HeaderEdge))
    .chain([SelectionMode::None, SelectionMode::Single, SelectionMode::Multiple].map(Prop::SelectionMode))
    .chain([ListStyle::Automatic, ListStyle::Plain, ListStyle::Framed].map(Prop::ListStyle))
    .chain([FileLookup::Disk, FileLookup::FileName, FileLookup::Folder].map(Prop::FileLookup))
    .chain([ImageFit::Contain, ImageFit::Stretch].map(Prop::ImageFit))
    .chain(
        [Cursor::Default, Cursor::Hidden, Cursor::System(SystemCursor::Text), Cursor::System(SystemCursor::Pointer)]
            .map(Prop::Cursor),
    )
    .chain([Placement::System, Placement::Centred].map(Prop::Placement));
    for prop in props {
        let carried = table::carried(&prop);
        assert!(matches!(carried, Carried::Enum(..)), "{prop:?} went as {carried:?}");
        assert_eq!(back(&carried).as_ref(), Some(&prop), "{prop:?} went as {carried:?}");
    }
}

#[test]
fn a_value_an_enum_hasnt_is_refused() {
    assert_eq!(table::enum_prop(mitsuami_sys::MIMI_ENUM_PROPERTY_TEXT_STYLE, 999), Some(Err(())));
    assert_eq!(table::enum_prop(-1, 0), None);
}
