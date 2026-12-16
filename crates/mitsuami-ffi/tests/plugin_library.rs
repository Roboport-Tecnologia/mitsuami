//! A Rust plug-in built as a library of its own (`tests/l10n-plugin`),
//! loaded as an app loads one. Its copy of mitsuami-model isn't the
//! host's and has no localization, so its `t!` and its numbers go through
//! the host's C calls: its catalogs stay apart from the app's, follow the
//! app's language, fall back to its own fallback, and its numbers are the
//! host's platform's. In `plugins.rs` a plug-in's model is the host's, so
//! that switch only runs here.

use std::cell::RefCell;
use std::ffi::{CStr, CString, c_char, c_void};

use mitsuami::core::{NodeId, Ui, View};
use mitsuami_ffi::*;
use mitsuami_test::prelude::*;

// The host's library has no extension in it: the plug-in is loaded.
mitsuami_ffi::extensions![];

const NAME: &CStr = c"MIMI_XLOCALE_words";

/// The plug-in's library, built now: Cargo builds a test's own crate for
/// the test to link, and a plug-in isn't linked, so a stale one would be
/// loaded. Cargo says where it put it.
fn built() -> std::path::PathBuf {
    let mut build = std::process::Command::new(env!("CARGO"));
    build.args(["build", "--package", "mitsuami-l10n-plugin", "--lib", "--message-format=json"]);
    build.arg("--manifest-path").arg(concat!(env!("CARGO_MANIFEST_DIR"), "/tests/l10n-plugin/Cargo.toml"));
    if !cfg!(debug_assertions) {
        build.arg("--release");
    }
    let out = build.stderr(std::process::Stdio::inherit()).output().expect("cargo runs");
    assert!(out.status.success(), "the plug-in doesn't build");
    // The line of the library's artifact names its files: the one with the
    // platform's ending is the library.
    let report = String::from_utf8(out.stdout).expect("cargo's report is UTF-8");
    report
        .lines()
        .filter(|line| line.contains("\"compiler-artifact\"") && line.contains("\"cdylib\""))
        .flat_map(|line| line.split('"'))
        .find(|text| text.ends_with(std::env::consts::DLL_SUFFIX))
        .map(std::path::PathBuf::from)
        .expect("cargo built the plug-in's library")
}

/// Loads the plug-in, once, by its whole path.
fn load() {
    static ONCE: std::sync::Once = std::sync::Once::new();
    ONCE.call_once(|| {
        let library = built();
        let path = CString::new(library.to_str().expect("a UTF-8 path")).unwrap();
        assert_eq!(unsafe { mimiLoadExtensionLibrary(path.as_ptr()) }, MIMI_SUCCESS);
    });
}

type CreateWords = unsafe extern "C" fn(MimiInstance, f64, *mut MimiNode, *mut MimiNode, *mut MimiNode) -> MimiResult;

static MESSAGES: std::sync::Mutex<Vec<String>> = std::sync::Mutex::new(Vec::new());

unsafe extern "C" fn on_message(
    _severity: MimiDebugMessageSeverityFlags,
    data: *const MimiDebugMessengerCallbackData,
    _user: *mut c_void,
) {
    let data = unsafe { &*data };
    let text = |p: *const c_char| unsafe { CStr::from_ptr(p) }.to_string_lossy().to_string();
    MESSAGES.lock().unwrap().push(format!(
        "{}: {} [{}]",
        text(data.functionName),
        text(data.message),
        text(data.messageId)
    ));
}

fn messages() -> Vec<String> {
    std::mem::take(&mut *MESSAGES.lock().unwrap())
}

thread_local! {
    static LANGUAGES: RefCell<Vec<String>> = const { RefCell::new(Vec::new()) };
}

/// The app's language, as the app's callback hears it change.
unsafe extern "C" fn on_event(event: *const MimiEventDataBaseHeader, _user: *mut c_void) {
    if unsafe { (*event).r#type } == MIMI_TYPE_EVENT_DATA_LANGUAGE_CHANGED {
        let e = unsafe { &*(event as *const MimiEventDataLanguageChanged) };
        let language = unsafe { CStr::from_ptr(e.language) }.to_string_lossy().into_owned();
        LANGUAGES.with(|l| l.borrow_mut().push(language));
    }
}

fn languages_heard() -> Vec<String> {
    LANGUAGES.with(|l| std::mem::take(&mut *l.borrow_mut()))
}

/// An instance driving the test's `Ui`, with the plug-in enabled, and a
/// messenger that hears warnings and errors.
struct Instance(MimiInstance);

impl Instance {
    fn attach(ui: &Ui) -> Instance {
        load();
        let messenger = MimiDebugMessengerCreateInfo {
            r#type: MIMI_TYPE_DEBUG_MESSENGER_CREATE_INFO,
            next: std::ptr::null(),
            messageSeverities: 0,
            pfnUserCallback: Some(on_message),
            userData: std::ptr::null_mut(),
        };
        let names = [NAME.as_ptr()];
        let info = MimiInstanceCreateInfo {
            r#type: MIMI_TYPE_INSTANCE_CREATE_INFO,
            next: (&raw const messenger).cast(),
            flags: 0,
            applicationInfo: MimiApplicationInfo {
                id: c"com.example.Words".as_ptr(),
                name: c"Words".as_ptr(),
                apiVersion: mimiGetApiVersion(),
            },
            iconName: std::ptr::null(),
            iconFile: std::ptr::null(),
            enabledExtensionCount: 1,
            enabledExtensionNames: names.as_ptr(),
            pfnEventCallback: Some(on_event),
            userData: std::ptr::null_mut(),
        };
        let mut instance = MimiInstance(0);
        assert_eq!(unsafe { mimiCreateInstance(&info, &mut instance) }, MIMI_SUCCESS, "{:?}", messages());
        assert_eq!(host::attach(instance, ui), MIMI_SUCCESS);
        Instance(instance)
    }

    /// The plug-in's function, as an app finds it.
    fn create_words(&self) -> CreateWords {
        let mut found: PFN_mimiVoidFunction = None;
        let name = c"mimiCreateWordsXLOCALE";
        assert_eq!(unsafe { mimiGetInstanceProcAddr(self.0, name.as_ptr(), &mut found) }, MIMI_SUCCESS);
        unsafe { std::mem::transmute::<unsafe extern "C" fn(), CreateWords>(found.expect("found")) }
    }
}

impl Drop for Instance {
    fn drop(&mut self) {
        assert_eq!(mimiDestroyInstance(self.0), MIMI_SUCCESS);
    }
}

/// A node the API made, mounted as a view.
struct Adopt(MimiNode);

impl View for Adopt {
    fn build(self, _: &Ui) -> NodeId {
        self.0.id()
    }
}

/// A string by the two-call idiom. Fluent isolates placeables in Unicode
/// marks, which are taken out.
fn two_call(call: impl Fn(u32, &mut u32, *mut c_char) -> MimiResult) -> String {
    let mut count = 0;
    assert_eq!(call(0, &mut count, std::ptr::null_mut()), MIMI_SUCCESS, "{:?}", messages());
    let mut buffer = vec![0 as c_char; count as usize];
    assert_eq!(call(count, &mut count, buffer.as_mut_ptr()), MIMI_SUCCESS);
    unsafe { CStr::from_ptr(buffer.as_ptr()) }.to_string_lossy().replace(['\u{2068}', '\u{2069}'], "")
}

/// What a node shows.
fn text(node: MimiNode) -> String {
    two_call(|capacity, count, buffer| unsafe {
        mimiGetTextProperty(node, MIMI_TEXT_PROPERTY_TEXT, capacity, count, buffer)
    })
}

/// `value` as the host's platform writes it in the app's language now,
/// with the plug-in's format: at most one decimal.
fn host_number(instance: &Instance, value: f64) -> String {
    let format = MimiNumberFormat {
        r#type: MIMI_TYPE_NUMBER_FORMAT,
        next: std::ptr::null(),
        mask: MIMI_NUMBER_FORMAT_MAXIMUM_FRACTION_DIGITS_BIT,
        style: 0,
        currency: std::ptr::null(),
        currencyDisplay: 0,
        useGrouping: MIMI_FALSE,
        minimumIntegerDigits: 0,
        minimumFractionDigits: 0,
        maximumFractionDigits: 1,
        minimumSignificantDigits: 0,
        maximumSignificantDigits: 0,
    };
    two_call(|capacity, count, buffer| unsafe { mimiFormatNumber(instance.0, value, &format, capacity, count, buffer) })
}

/// The app's message `files`, which the plug-in's catalogs have too.
fn app_files(instance: &Instance) -> String {
    two_call(|capacity, count, buffer| unsafe {
        mimiTranslate(instance.0, c"files".as_ptr(), 0, std::ptr::null(), capacity, count, buffer)
    })
}

fn locale(language: &'static CStr, source: &'static CStr) -> MimiLocale {
    MimiLocale { language: language.as_ptr(), source: source.as_ptr() }
}

/// The plug-in's texts: its own catalogs, not the app's message of the
/// same id; in the app's language as it changes, heard and shown again;
/// its own fallback for a language it lacks; and its numbers, in messages
/// and out, written by the host's platform.
#[mitsuami_test::test]
async fn a_plug_ins_own_library_translates_through_its_host(app: TestApp) {
    let instance = Instance::attach(app.ui());
    let theirs = [
        locale(c"en-US", c"files = The app's files\n"),
        locale(c"pt-BR", c"files = Os arquivos do app\n"),
        locale(c"ja", c"files = \xe3\x83\x95\xe3\x82\xa1\xe3\x82\xa4\xe3\x83\xab\n"),
    ];
    assert_eq!(unsafe { mimiSetLocales(instance.0, 3, theirs.as_ptr(), c"en-US".as_ptr()) }, MIMI_SUCCESS);
    let create = instance.create_words();
    let words = |count: f64| {
        let (mut column, mut files, mut number) = (MimiNode::NULL, MimiNode::NULL, MimiNode::NULL);
        let result = unsafe { create(instance.0, count, &mut column, &mut files, &mut number) };
        assert_eq!(result, MIMI_SUCCESS, "{:?}", messages());
        (column, files, number)
    };
    let (many, files, number) = words(1234.56);
    let (one, file, _) = words(1.0);
    app.mount(move || Adopt(many));
    app.mount(move || Adopt(one));
    app.settle().await;
    languages_heard();

    // English, from its catalogs, and the app's message stays the app's.
    let en = host_number(&instance, 1234.56);
    assert_eq!(text(files), format!("{en} files"));
    assert_eq!(text(file), "One file");
    assert_eq!(text(number), en);
    assert_eq!(app_files(&instance), "The app's files");

    // Portuguese, which both have: heard, and shown again.
    assert_eq!(unsafe { mimiSetLanguage(instance.0, c"pt-BR".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(languages_heard(), ["pt-BR"]);
    let pt = host_number(&instance, 1234.56);
    assert_eq!(text(files), format!("{pt} arquivos"));
    assert_eq!(text(file), "Um arquivo");
    assert_eq!(text(number), pt);
    assert_eq!(app_files(&instance), "Os arquivos do app");

    // Japanese, which the app has and the plug-in doesn't: its own
    // fallback, Portuguese, not the app's English.
    assert_eq!(unsafe { mimiSetLanguage(instance.0, c"ja".as_ptr()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(languages_heard(), ["ja"]);
    assert_eq!(text(files), format!("{} arquivos", host_number(&instance, 1234.56)));
    assert_eq!(text(file), "Um arquivo");
    assert_eq!(app_files(&instance), "\u{30d5}\u{30a1}\u{30a4}\u{30eb}");

    // Back to the user's.
    assert_eq!(unsafe { mimiSetLanguage(instance.0, std::ptr::null()) }, MIMI_SUCCESS);
    app.settle().await;
    assert_eq!(text(file), "One file");
    let said = messages();
    assert!(said.is_empty(), "nothing missing or refused: {said:?}");
}

mitsuami_test::main!();
