fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").as_deref() != Ok("windows") {
        return;
    }
    // Match the existing preview worker's stack budget. Debug interpreter frames
    // can exceed Windows' 1 MiB default even without diagnostics. Set this only
    // on the executable; libraries retain their caller's execution environment.
    match std::env::var("CARGO_CFG_TARGET_ENV").as_deref() {
        Ok("msvc") => println!("cargo:rustc-link-arg-bin=conlang=/STACK:16777216"),
        Ok("gnu") => println!("cargo:rustc-link-arg-bin=conlang=-Wl,--stack,16777216"),
        _ => {}
    }
}
