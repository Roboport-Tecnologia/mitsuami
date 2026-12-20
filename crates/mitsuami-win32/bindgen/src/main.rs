//! Generates `src/bindings.rs` for `mitsuami-win32` from the Windows SDK's
//! metadata, which `windows-bindgen` carries: minimal mode and member-level
//! filters, as WinUI's bindings are made, but no Windows App SDK.

use std::path::PathBuf;
use std::process::Command;

fn main() {
    let tool = PathBuf::from(env!("CARGO_MANIFEST_DIR"));
    let output = tool.parent().unwrap().join("src").join("bindings.rs");

    let mut bindgen = windows_bindgen::builder();
    bindgen.input_default();
    bindgen
        .output(&output)
        .implements(["Windows.Win32.IDropTarget"])
        .minimal()
        .flat()
        .filter_file(tool.join("filter.txt"))
        .write();
    // Format with the workspace's settings, so `cargo fmt` leaves it alone.
    let workspace = tool.ancestors().nth(3).unwrap();
    let status = Command::new("rustfmt")
        .args(["--edition", "2024", "--config-path"])
        .arg(workspace.join("rustfmt.toml"))
        .arg(&output)
        .status()
        .expect("spawn rustfmt");
    assert!(status.success(), "rustfmt failed");
    println!("wrote {}", output.display());
}
