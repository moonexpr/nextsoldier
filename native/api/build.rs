//! Which build of the engine this binary is for, as two cfgs every crate of the workspace
//! reads (each has this script):
//!
//! - `engine = "win64" | "linux64"`: whose layout and calling convention the code takes
//!   (`nextbot2_api::memory::platform`). The target's own where GMod has such a server, else
//!   win64's, so the layout's pure logic builds and is tested anywhere. `NEXTBOT2_ENGINE`
//!   names it instead, to test one engine's column on another's host.
//! - `engine_bound`: the target is that engine's own, so the binding to it is built. Without
//!   it the binary publishes a refusal (`engine::unbound`).

use std::env;
use std::path::PathBuf;

/// `layout.toml` made into the constants the crate's modules include.
mod layout {
    include!("../layout/generate.rs");
}

fn main() {
    println!("cargo:rerun-if-env-changed=NEXTBOT2_ENGINE");
    println!("cargo:rustc-check-cfg=cfg(engine, values(\"win64\", \"linux64\"))");
    println!("cargo:rustc-check-cfg=cfg(engine_bound)");
    let os = env::var("CARGO_CFG_TARGET_OS").unwrap_or_default();
    let arch = env::var("CARGO_CFG_TARGET_ARCH").unwrap_or_default();
    let native = match (os.as_str(), arch.as_str()) {
        ("windows", "x86_64") => Some("win64"),
        ("linux", "x86_64") => Some("linux64"),
        _ => None,
    };
    let asked = env::var("NEXTBOT2_ENGINE").ok();
    let engine = match asked.as_deref() {
        None => native.unwrap_or("win64"),
        Some("win64") => "win64",
        Some("linux64") => "linux64",
        Some(other) => panic!("NEXTBOT2_ENGINE is win64 or linux64, not {other:?}"),
    };
    println!("cargo:rustc-cfg=engine=\"{engine}\"");
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets it for a build script"));
    let built = layout::Engine::named(engine).expect("engine is one of the two just matched");
    layout::write(&manifest.join("layout.toml"), &out, built);
    if native == Some(engine) {
        println!("cargo:rustc-cfg=engine_bound");
    }
}
