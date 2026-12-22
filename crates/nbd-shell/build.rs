//! Links `gtk4-layer-shell` when the `layer-shell` feature is enabled.
//!
//! The native library is optional. Its location comes from pkg-config, so
//! set `PKG_CONFIG_PATH` when it is installed outside the default prefix.

use std::process::Command;

fn main() {
    println!("cargo:rerun-if-env-changed=PKG_CONFIG_PATH");
    if std::env::var_os("CARGO_FEATURE_LAYER_SHELL").is_none() {
        return;
    }

    let output = Command::new("pkg-config")
        .args(["--libs", "gtk4-layer-shell-0"])
        .output();

    let Ok(output) = output else {
        panic!("layer-shell feature requires gtk4-layer-shell; pkg-config could not run");
    };
    if !output.status.success() {
        panic!(
            "layer-shell feature requires gtk4-layer-shell; \
             install it and set PKG_CONFIG_PATH (see README)"
        );
    }

    let flags = String::from_utf8_lossy(&output.stdout);
    for flag in flags.split_whitespace() {
        if let Some(path) = flag.strip_prefix("-L") {
            println!("cargo:rustc-link-search=native={path}");
        } else if let Some(lib) = flag.strip_prefix("-l") {
            println!("cargo:rustc-link-lib=dylib={lib}");
        }
    }
}
