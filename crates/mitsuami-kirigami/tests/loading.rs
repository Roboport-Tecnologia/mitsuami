//! With the `dlopen` feature the program links no Qt, and loads it only
//! when it asks whether Kirigami can run (`available`), so a `gtk-kde`
//! app starts where Qt isn't installed. Needs Qt, Kirigami and
//! qqc2-desktop-style installed, as the other Kirigami tests do.
//!
//! A plain `main` (harness = false): what's mapped is the process's, and
//! nothing else may load Qt first.

#[cfg(target_os = "linux")]
fn qt_mapped() -> bool {
    let maps = std::fs::read_to_string("/proc/self/maps").expect("/proc/self/maps");
    maps.lines().any(|line| line.contains("libQt6"))
}

#[cfg(target_os = "linux")]
fn main() {
    // The dynamic linker maps what the program links before `main`.
    assert!(!qt_mapped(), "the program links Qt");
    if let Err(why) = mitsuami_kirigami::available() {
        panic!("Kirigami can't run here: {why}");
    }
    assert!(qt_mapped(), "asking whether Kirigami can run loads Qt");
    println!("loading: ok");
}

#[cfg(not(target_os = "linux"))]
fn main() {}
