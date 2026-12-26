use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let zig_bin = env::var("LAN_ZIG_BIN").unwrap_or_else(|_| "zig".to_string());
    let target = env::var("TARGET").expect("TARGET environment variable must be set");
    let host = env::var("HOST").expect("HOST environment variable must be set");
    let profile = env::var("PROFILE").unwrap_or_else(|_| "debug".to_string());
    let manifest_dir = PathBuf::from(
        env::var("CARGO_MANIFEST_DIR").expect("CARGO_MANIFEST_DIR environment variable must be set"),
    );
    let out_dir =
        PathBuf::from(env::var("OUT_DIR").expect("OUT_DIR environment variable must be set"));

    let zig_target = match target.as_str() {
        "aarch64-apple-ios" => Some("aarch64-ios"),
        "aarch64-apple-ios-sim" => Some("aarch64-ios-simulator"),
        "aarch64-linux-android" => Some("aarch64-linux-android"),
        "x86_64-linux-android" => Some("x86_64-linux-android"),
        t if t == host => None,
        other => panic!("unsupported TARGET for zig-core build: {other}"),
    };

    let zig_optimize = if profile == "release" {
        "ReleaseSafe"
    } else {
        "Debug"
    };

    let zig_core_dir = manifest_dir.join("../../zig-core");
    let zig_out = out_dir.join("zig-out");
    let zig_cache = out_dir.join("zig-cache");
    let zig_global_cache = out_dir.join("zig-global-cache");

    let mut cmd = Command::new(&zig_bin);
    cmd.current_dir(&zig_core_dir)
        .arg("build")
        .arg(format!("-Doptimize={zig_optimize}"));

    if let Some(t) = zig_target {
        cmd.arg(format!("-Dtarget={t}"));
    }

    let status = cmd
        .arg("--prefix")
        .arg(&zig_out)
        .arg("--cache-dir")
        .arg(&zig_cache)
        .arg("--global-cache-dir")
        .arg(&zig_global_cache)
        .status()
        .unwrap_or_else(|err| panic!("failed to execute zig binary '{zig_bin}': {err}"));

    if !status.success() {
        panic!("zig build failed with status: {status}");
    }

    println!(
        "cargo:rustc-link-search=native={}",
        zig_out.join("lib").display()
    );
    println!("cargo:rustc-link-lib=static=zig_core");

    println!("cargo:rerun-if-env-changed=LAN_ZIG_BIN");
    for rel in [
        "build.zig",
        "include/zig_core.h",
        "src",
        "src/lib.zig",
        "src/status.zig",
        "src/c_alloc.zig",
        "src/ring_buffer.zig",
        "src/danmaku_engine.zig",
        "src/mask_parser.zig",
        "src/live_codec.zig",
        "vendor",
    ] {
        println!(
            "cargo:rerun-if-changed={}",
            zig_core_dir.join(rel).display()
        );
    }
}
