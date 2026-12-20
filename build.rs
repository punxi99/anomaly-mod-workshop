use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/workshop.ico");
    println!("cargo:rerun-if-changed=assets/app.rc");
    if env::var("CARGO_CFG_TARGET_ENV").unwrap() == "gnu" {
        let res = PathBuf::from(env::var_os("OUT_DIR").unwrap()).join("app.o");
        if Command::new("windres")
            .args(["assets/app.rc", "-O", "coff", "-o"])
            .arg(&res)
            .status()
            .is_ok_and(|s| s.success())
        {
            println!("cargo:rustc-link-arg={}", res.display())
        }
    }
}
