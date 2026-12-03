use std::process::Command;

fn main() {
    println!("cargo:rustc-check-cfg=cfg(gexiv2_015)");
    println!("cargo:rerun-if-changed=build.rs");

    let library = pkg_config::Config::new().probe("gexiv2").expect(
        "gexiv2 not found via pkg-config. Install it first (Linux: libgexiv2-dev, \
         macOS: brew install gexiv2).",
    );

    let mut parts = library.version.split('.');
    let major = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);
    let minor = parts
        .next()
        .and_then(|value| value.parse::<u32>().ok())
        .unwrap_or(0);

    // gexiv2 0.15 introduced GError parameters and GObject based metadata
    // objects (removing gexiv2_metadata_free).
    if (major, minor) >= (0, 15) {
        println!("cargo:rustc-cfg=gexiv2_015");
    }

    // Helpful diagnostic, kept out of the build output unless requested.
    if std::env::var_os("GEXIV2_BUILD_VERBOSE").is_some() {
        let _ = Command::new("true");
        println!("cargo:warning=building against gexiv2 {}", library.version);
    }
}
