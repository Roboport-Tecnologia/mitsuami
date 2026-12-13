//! clang-tidy finds nothing in the C++ shim, with the repository's
//! `.clang-tidy` (the analyzer and the compiler's warnings, each finding an
//! error), where clang-tidy is installed. Qt's headers are system headers,
//! as the build sees them: what's in them isn't the shim's. Its layout is
//! clang-format's, which CI's formatting check checks.

use std::path::Path;
use std::process::Command;

fn main() {
    // Set by the build script when it builds the shim; not under
    // `MITSUAMI_SKIP_QT`, where there's no shim to lint.
    let Some(includes) = option_env!("MITSUAMI_KIRIGAMI_QT_INCLUDES") else {
        return println!("the shim wasn't built: it isn't linted");
    };
    let dir = Path::new(env!("CARGO_MANIFEST_DIR"));
    let status = Command::new("clang-tidy")
        .current_dir(dir)
        .args(["--quiet", "--header-filter=cpp/.*", "cpp/shim.cpp", "--", "-std=c++17", "-fPIC", "-Icpp"])
        .args(std::env::split_paths(includes).flat_map(|include| ["-isystem".into(), include.into_os_string()]))
        .status();
    match status {
        Ok(status) => assert!(status.success(), "clang-tidy finds something in cpp/shim.cpp"),
        Err(_) => println!("clang-tidy isn't installed: cpp/shim.cpp isn't linted"),
    }
}
