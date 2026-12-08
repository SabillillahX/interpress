//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-providers/src/lib.rs
//! FluentRead Providers - Translation provider implementations

pub mod deepl;
pub mod deeplx;
pub mod error;
pub mod google;
pub mod microsoft;
pub mod mymemory;
pub mod provider;
pub mod registry;

pub use error::ProviderError;
pub use provider::{ProviderCapabilities, ProviderRequest, ProviderResponse, TranslationProvider};
pub use registry::ProviderRegistry;
