//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/portal/mod.rs
//! XDG Desktop Portal implementations

pub mod screencast;
pub mod screenshot;
pub mod shortcuts;

pub use screencast::PortalScreenCast;
pub use screenshot::PortalScreenshot;
pub use shortcuts::PortalShortcuts;
