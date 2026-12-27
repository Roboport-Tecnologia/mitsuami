//! Which native toolkit the app runs on.

/// A native toolkit mitsuami shows apps with.
#[non_exhaustive]
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Toolkit {
    /// AppKit, on macOS.
    AppKit,
    /// WinUI 3, on Windows, with the Windows App Runtime.
    WinUI,
    /// The classic Win32 controls, on Windows (the `win32` and
    /// `win32-fallback` features).
    Win32,
    /// GTK 4, on Linux.
    Gtk,
    /// Qt Quick and Kirigami, on Linux (the `kde` and `gtk-kde` features).
    Kirigami,
}

/// The toolkit the app runs on. Settled when mitsuami was built, but with
/// the `win32-fallback` and `gtk-kde` features, where it's chosen the
/// first time it's asked (which [`App::run`](crate::App::run) does, before
/// any window). With `win32-fallback`, `MITSUAMI_BACKEND=winui` or
/// `=win32` picks one, and otherwise it's WinUI where the Windows App
/// Runtime can join the process (a package that depends on it, or
/// Windows 11 24H2 with it installed), Win32 where it can't. With `gtk-kde`,
/// `MITSUAMI_BACKEND=gtk` or `=kirigami` picks one, and otherwise it's
/// Kirigami in a KDE Plasma session (`XDG_CURRENT_DESKTOP` names KDE)
/// where it can run (Qt, Kirigami and KDE's style installed:
/// `mitsuami_kirigami::available`), GTK elsewhere. `platform!`'s toolkit
/// arms follow it.
pub fn toolkit() -> Toolkit {
    #[cfg(target_os = "macos")]
    return Toolkit::AppKit;
    #[cfg(all(target_os = "linux", feature = "kde"))]
    return Toolkit::Kirigami;
    #[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
    return chosen();
    #[cfg(all(target_os = "linux", not(feature = "kde"), not(feature = "gtk-kde")))]
    return Toolkit::Gtk;
    #[cfg(all(windows, feature = "win32"))]
    return Toolkit::Win32;
    #[cfg(all(windows, not(feature = "win32"), not(feature = "win32-fallback")))]
    return Toolkit::WinUI;
    #[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
    return chosen();
    #[cfg(not(any(target_os = "macos", target_os = "linux", windows)))]
    panic!("mitsuami: no native toolkit for this platform");
}

#[cfg(all(windows, feature = "win32-fallback", not(feature = "win32")))]
fn chosen() -> Toolkit {
    static CHOSEN: std::sync::OnceLock<Toolkit> = std::sync::OnceLock::new();
    *CHOSEN.get_or_init(|| match std::env::var("MITSUAMI_BACKEND").as_deref() {
        Ok("win32") => Toolkit::Win32,
        Ok("winui") => Toolkit::WinUI,
        _ if mitsuami_winui::runtime_available() => Toolkit::WinUI,
        _ => Toolkit::Win32,
    })
}

#[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
fn chosen() -> Toolkit {
    static CHOSEN: std::sync::OnceLock<Toolkit> = std::sync::OnceLock::new();
    *CHOSEN.get_or_init(|| match std::env::var("MITSUAMI_BACKEND").as_deref() {
        Ok("kirigami") => Toolkit::Kirigami,
        Ok("gtk") => Toolkit::Gtk,
        // A colon-separated list, "KDE" in Plasma.
        _ if std::env::var("XDG_CURRENT_DESKTOP")
            .is_ok_and(|d| d.split(':').any(|d| d.eq_ignore_ascii_case("kde")))
            && kirigami_available() =>
        {
            Toolkit::Kirigami
        }
        _ => Toolkit::Gtk,
    })
}

/// Whether Kirigami can run here: Plasma without it runs the app on GTK,
/// and says why.
#[cfg(all(target_os = "linux", feature = "gtk-kde", not(feature = "kde")))]
fn kirigami_available() -> bool {
    mitsuami_kirigami::available()
        .inspect_err(|why| eprintln!("mitsuami: running on GTK, as Kirigami can't run here: {why}"))
        .is_ok()
}
