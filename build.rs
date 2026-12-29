use std::{env, path::PathBuf, process::Command};
fn main() {
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    println!("cargo:rerun-if-changed=assets");
    let gnu = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu";
    let dst =
        PathBuf::from(env::var_os("OUT_DIR").unwrap()).join(if gnu { "app.o" } else { "app.res" });
    let r = if gnu {
        let tool = env::var("WINDRES").unwrap_or_else(|_| {
            if cfg!(windows) {
                "windres".into()
            } else {
                "x86_64-w64-mingw32-windres".into()
            }
        });
        Command::new(tool)
            .args(["-i", "assets/app.rc", "-O", "coff", "-o"])
            .arg(&dst)
            .status()
    } else {
        Command::new("rc.exe")
            .args(["/nologo", "/fo"])
            .arg(&dst)
            .arg("assets/app.rc")
            .status()
    };
    assert!(
        r.is_ok_and(|s| s.success()),
        "A Windows resource compiler (windres or rc.exe) is required."
    );
    println!("cargo:rustc-link-arg={}", dst.display());
}
