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
pub use provider::{ProviderCapabilities, ProviderConfig, ProviderRequest, ProviderResponse, ProviderStatus, TranslationProvider};
pub use registry::{ProviderRegistry, SharedRegistry, create_shared_registry};
