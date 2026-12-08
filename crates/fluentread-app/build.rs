//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/build.rs
//! Build script to compile GResources

use std::env;
use std::path::PathBuf;

fn main() {
    println!("cargo:warning=build.rs is running!");
    let crate_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let resources_dir = crate_dir.join("resources");
    let gresource_xml = resources_dir.join("fluentread.gresource.xml");

    // Tell cargo to rerun if the resource files change
    println!("cargo:rerun-if-changed={}", gresource_xml.display());
    println!(
        "cargo:rerun-if-changed={}",
        resources_dir.join("translation_window.ui").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        resources_dir.join("settings_window.ui").display()
    );
    println!(
        "cargo:rerun-if-changed={}",
        resources_dir.join("style.css").display()
    );

    // Compile the gresource using glib_build_tools
    println!("cargo:warning=Running glib_build_tools::compile_resources...");
    glib_build_tools::compile_resources(
        &[&resources_dir],
        gresource_xml.to_str().unwrap(),
        "fluentread.gresource",
    );

    println!("cargo:warning=GResource compiled successfully");
}
