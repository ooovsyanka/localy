use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    println!("cargo:rerun-if-changed=assets/app.rc");
    println!("cargo:rerun-if-changed=assets/icon.ico");

    if env::var("CARGO_CFG_TARGET_OS").as_deref() == Ok("windows") {
        let out_dir = PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR not set"));
        let res_path = out_dir.join("app_icon.o");

        let status = Command::new("windres")
            .args([
                "-I",
                "assets",
                "-i",
                "assets/app.rc",
                "-O",
                "coff",
                "-o",
                res_path.to_str().expect("invalid out path"),
            ])
            .status();

        match status {
            Ok(s) if s.success() => {
                println!("cargo:rustc-link-arg={}", res_path.display());
            }
            Ok(s) => panic!("windres failed with status: {}", s),
            Err(e) => panic!("failed to invoke windres: {}", e),
        }
    }
}
