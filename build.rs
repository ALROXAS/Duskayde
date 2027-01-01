//! Puts the icon and the name into the exe; icon/make.py makes the file.
fn main() {
    // a folder that is not part of this: other names and lists, see src/extra.rs. DUSKAYDE_PLAIN=1: as if it was not there
    println!("cargo:rustc-check-cfg=cfg(private, plus)");
    println!("cargo:rerun-if-env-changed=DUSKAYDE_EDITION");
    println!("cargo:rerun-if-env-changed=DUSKAYDE_PLAIN");
    println!("cargo:rerun-if-changed=private");
    let mut name = "icon/duskayde.o";
    if std::path::Path::new("private/extra.rs").is_file() && std::env::var_os("DUSKAYDE_PLAIN").is_none() {
        println!("cargo:rustc-cfg=private");
        name = "private/full.o";
        if std::env::var("DUSKAYDE_EDITION").is_ok_and(|e| e == "plus") { println!("cargo:rustc-cfg=plus"); name = "private/plus.o"; }
    }
    let d = std::env::var("CARGO_MANIFEST_DIR").unwrap();
    println!("cargo:rerun-if-changed=icon/duskayde.o");
    println!("cargo:rerun-if-env-changed=CARGO_MANIFEST_DIR"); // the folder moved
    println!("cargo:rustc-link-arg-bins={d}/{name}");
}
