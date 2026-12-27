//! Which native toolkit the app runs on.

/// The toolkit, as a UI reports it too (`Ui::toolkit`, which a plug-in's
/// views ask): one enum for both.
pub use mitsuami_core::backend::Toolkit;

/// The toolkit the app runs on. Settled when mitsuami was built, but with
/// the `win32-fallback` and `gtk-kde` features, where it's chosen as the
/// app starts ([`App::run`](crate::App::run), before any window), among
/// the toolkits the app allows ([`App::toolkits`](crate::App::toolkits)).
/// With `win32-fallback`, `MITSUAMI_BACKEND=winui` or `=win32` picks one,
/// and otherwise it's WinUI where the Windows App Runtime can join the
/// process (a package that depends on it, or Windows 11 24H2 with it
/// installed), Win32 where it can't. With `gtk-kde`,
/// `MITSUAMI_BACKEND=gtk` or `=kirigami` picks one, and otherwise it's
/// Kirigami in a KDE Plasma session (`XDG_CURRENT_DESKTOP` names KDE)
/// where it can run (Qt, Kirigami and KDE's style installed:
/// `mitsuami_kirigami::available`), GTK elsewhere. Asked before the app
/// starts, it's what would be chosen with every toolkit allowed.
/// `platform!`'s toolkit arms follow it.
pub fn toolkit() -> Toolkit {
    #[cfg(target_os = "macos")]
    return Toolkit::AppKit;
    #[cfg(all(target_os = "linux", feature = "kde"))]
    return Toolkit::Kirigami;
    #[cfg(all(target_os = "linux", not(feature = "kde"), not(feature = "gtk-kde")))]
    return Toolkit::Gtk;
    #[cfg(all(windows, feature = "win32"))]
    return Toolkit::Win32;
    #[cfg(all(windows, not(feature = "win32"), not(feature = "win32-fallback")))]
    return Toolkit::WinUI;
    #[cfg(any(
        all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")),
        all(windows, feature = "win32-fallback", not(feature = "win32"))
    ))]
    return SETTLED.get().copied().unwrap_or_else(|| choose(&[]).map_or(FALLBACK, |(toolkit, _)| toolkit));
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    panic!("mitsuami: no native toolkit for this platform");
}

/// Settles the toolkit the app runs on, among `allowed` (empty: any), as
/// the app starts: the C API's `mimiCreateInstance` and [`App::run`]
/// call it. With what to warn of (`MITSUAMI_BACKEND` naming one the app
/// refused), or why none of them can run here. Settled once: a later call
/// agrees with the first, or fails.
///
/// [`App::run`]: crate::App::run
#[doc(hidden)]
pub fn settle_toolkit(allowed: &[Toolkit]) -> Result<(Toolkit, Option<String>), String> {
    #[cfg(any(
        all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")),
        all(windows, feature = "win32-fallback", not(feature = "win32"))
    ))]
    {
        if let Some(settled) = SETTLED.get() {
            return allows(allowed, *settled)
                .then_some((*settled, None))
                .ok_or_else(|| format!("the app runs on {settled:?} already, which it doesn't allow now"));
        }
        let (toolkit, warning) = choose(allowed)?;
        let toolkit = *SETTLED.get_or_init(|| toolkit);
        Ok((toolkit, warning))
    }
    // One toolkit built: the app takes it or none.
    #[cfg(not(any(
        all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")),
        all(windows, feature = "win32-fallback", not(feature = "win32"))
    )))]
    {
        let built = toolkit();
        allows(allowed, built)
            .then_some((built, None))
            .ok_or_else(|| format!("this build of mitsuami has {built:?} only, which the app doesn't allow"))
    }
}

/// Whether `allowed` (empty: any) has `toolkit`.
fn allows(allowed: &[Toolkit], toolkit: Toolkit) -> bool {
    allowed.is_empty() || allowed.contains(&toolkit)
}

#[cfg(any(
    all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")),
    all(windows, feature = "win32-fallback", not(feature = "win32"))
))]
static SETTLED: std::sync::OnceLock<Toolkit> = std::sync::OnceLock::new();

/// What the user's environment picks (`MITSUAMI_BACKEND`), among `allowed`:
/// a toolkit, or a warning that it named one the app refused.
#[cfg(any(
    all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")),
    all(windows, feature = "win32-fallback", not(feature = "win32"))
))]
fn picked(allowed: &[Toolkit], names: &[(&str, Toolkit)]) -> (Option<Toolkit>, Option<String>) {
    let Ok(name) = std::env::var("MITSUAMI_BACKEND") else { return (None, None) };
    match names.iter().find(|(n, _)| *n == name) {
        Some((_, toolkit)) if allows(allowed, *toolkit) => (Some(*toolkit), None),
        Some((_, toolkit)) => (
            None,
            Some(format!(
                "MITSUAMI_BACKEND={name} names {toolkit:?}, which the app doesn't allow: chosen as without it"
            )),
        ),
        None => (None, None),
    }
}

#[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
const FALLBACK: Toolkit = Toolkit::Win32;

#[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
fn choose(allowed: &[Toolkit]) -> Result<(Toolkit, Option<String>), String> {
    let (picked, warning) = picked(allowed, &[("win32", Toolkit::Win32), ("winui", Toolkit::WinUI)]);
    if let Some(toolkit) = picked {
        return Ok((toolkit, warning));
    }
    if allows(allowed, Toolkit::WinUI) && mitsuami_winui::runtime_available() {
        return Ok((Toolkit::WinUI, warning));
    }
    if allows(allowed, Toolkit::Win32) {
        return Ok((Toolkit::Win32, warning));
    }
    Err(if allows(allowed, Toolkit::WinUI) {
        "the app allows only WinUI here, and the Windows App Runtime can't join this process".into()
    } else {
        "the app allows neither WinUI nor Win32".into()
    })
}

#[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
const FALLBACK: Toolkit = Toolkit::Gtk;

#[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
fn choose(allowed: &[Toolkit]) -> Result<(Toolkit, Option<String>), String> {
    let (picked, mut warning) = picked(allowed, &[("kirigami", Toolkit::Kirigami), ("gtk", Toolkit::Gtk)]);
    if let Some(toolkit) = picked {
        return Ok((toolkit, warning));
    }
    // A colon-separated list, "KDE" in Plasma.
    let plasma =
        std::env::var("XDG_CURRENT_DESKTOP").is_ok_and(|d| d.split(':').any(|d| d.eq_ignore_ascii_case("kde")));
    let order = if plasma { [Toolkit::Kirigami, Toolkit::Gtk] } else { [Toolkit::Gtk, Toolkit::Kirigami] };
    // Kirigami only where it can run: Plasma without Qt or Kirigami runs
    // the app on GTK, and says why.
    let mut unavailable = None;
    for toolkit in order.into_iter().filter(|toolkit| allows(allowed, *toolkit)) {
        if toolkit == Toolkit::Kirigami
            && let Err(why) = mitsuami_kirigami::available()
        {
            unavailable = Some(why);
            continue;
        }
        if let Some(why) = unavailable.as_ref().filter(|_| plasma) {
            warning.get_or_insert_with(|| format!("running on GTK, as Kirigami can't run here: {why}"));
        }
        return Ok((toolkit, warning));
    }
    Err(match unavailable {
        Some(why) => format!("the app allows only Kirigami here, which can't run: {why}"),
        None => "the app allows neither GTK nor Kirigami".into(),
    })
}
