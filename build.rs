// Встраивает значок и манифест. app.res готовится из app.rc:
// windres -c 65001 app.rc -O res -o app.res  (или rc.exe /fo app.res app.rc)
use std::{env, process::Command};

fn main() {
    for f in ["app.rc", "app.res", "app.ico", "app.manifest"] {
        println!("cargo:rerun-if-changed={}", f);
    }
    if env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    let dir = env::var("CARGO_MANIFEST_DIR").unwrap();
    if env::var("CARGO_CFG_TARGET_ENV").as_deref() == Ok("msvc") {
        println!("cargo:rustc-link-arg-bins=/MANIFEST:NO");
        println!("cargo:rustc-link-arg-bins={}\\app.res", dir);
    } else {
        let obj = format!("{}/app.o", env::var("OUT_DIR").unwrap());
        let status = Command::new("x86_64-w64-mingw32-windres")
            .args(["-c", "65001", "app.rc", "-O", "coff", "-o", &obj])
            .status();
        assert!(status.map_or(false, |s| s.success()), "windres не сработал");
        println!("cargo:rustc-link-arg-bins={}", obj);
    }
}
