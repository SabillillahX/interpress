//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-platform/src/lib.rs
//! Platform integration layer - implements core traits for Linux desktop

pub mod atspi;
pub mod capture;
pub mod clipboard;
pub mod error;
pub mod factory;
pub mod gnome;
pub mod layer_shell;
pub mod notification;
pub mod portal;
pub mod tray;
pub mod x11;

use crate::factory::PlatformFactoryImpl;
use fluentread_core::traits::PlatformFactory;
use fluentread_core::CoreResult;

pub async fn create_platform_factory() -> CoreResult<Box<dyn PlatformFactory>> {
    let factory = PlatformFactoryImpl::new().await?;
    Ok(Box::new(factory))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn test_factory_creation() {
        let factory = create_platform_factory().await;
        assert!(factory.is_ok());
    }
}
