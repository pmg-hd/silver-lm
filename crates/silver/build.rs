//! Gives the Windows executable its icon and name.

use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=windows");
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() != Ok("gnu") {
        println!("cargo:warning=only the GNU toolchain embeds the icon of the executable");
        return;
    }
    let object = PathBuf::from(env::var_os("OUT_DIR").expect("set by cargo")).join("silver.o");
    let part = |name: &str| env::var(name).expect("set by cargo");
    let version = format!(
        "{},{},{},0",
        part("CARGO_PKG_VERSION_MAJOR"),
        part("CARGO_PKG_VERSION_MINOR"),
        part("CARGO_PKG_VERSION_PATCH")
    );
    // The prefixed tool belongs to the cross compiler, the plain one to MinGW on Windows itself.
    let built = ["x86_64-w64-mingw32-windres", "windres"].into_iter().any(|tool| {
        Command::new(tool)
            .current_dir("windows")
            .args(["silver.rc", "-O", "coff", "-D"])
            .arg(format!("VERSION_NUMBERS={version}"))
            .arg("-o")
            .arg(&object)
            .status()
            .is_ok_and(|status| status.success())
    });
    assert!(built, "windres could not compile windows/silver.rc");
    println!("cargo:rustc-link-arg-bins={}", object.display());
}
