//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-app/src/resources.rs
//! GResource registration

/// Register compiled GResources
/// Uses the gio::resources_register_include! macro to include and register
/// the GResource binary compiled by glib_build_tools in build.rs.
pub fn register_resources() {
    gio::resources_register_include!("fluentread.gresource").expect("Failed to register GResource");
}
