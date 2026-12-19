fn main() {
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    println!("cargo:rerun-if-changed=assets/calendar.ico");
    println!("cargo:rerun-if-changed=assets/calendar.rc");
    let out = std::path::PathBuf::from(std::env::var_os("OUT_DIR").unwrap()).join("calendar.res");
    let status = std::process::Command::new("rc.exe")
        .args(["/nologo", "/fo"]).arg(&out).arg("assets/calendar.rc")
        .status().expect("Windows SDK rc.exe required; run build-native.cmd");
    assert!(status.success(), "Failed to embed calendar icon");
    println!("cargo:rustc-link-arg-bin=li-calendar-native={}", out.display());
}
