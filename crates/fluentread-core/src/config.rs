//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/config.rs
//! Configuration types and management

use crate::traits::HotkeyAction;
use crate::CoreResult;
use directories::ProjectDirs;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AppConfig {
    pub general: GeneralConfig,
    pub translation: TranslationConfig,
    pub hotkeys: HotkeyConfig,
    pub ocr: OcrConfig,
    pub ui: UiConfig,
    pub advanced: AdvancedConfig,
    #[serde(skip)]
    pub(crate) custom_config_path: Option<PathBuf>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct GeneralConfig {
    #[serde(default = "default_source_language")]
    pub source_language: String,
    pub target_language: String,
    pub auto_detect_source: bool,
    pub start_on_login: bool,
    pub start_minimized: bool,
    pub check_updates: bool,
    pub theme: Theme,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum Theme {
    System,
    Light,
    Dark,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationConfig {
    pub provider: String,
    pub providers: HashMap<String, ProviderConfig>,
    pub chunk_size: usize,
    pub timeout_secs: u64,
    pub retry_count: u32,
    pub cache_enabled: bool,
    pub cache_ttl_days: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ProviderConfig {
    #[serde(skip)]
    pub api_key: Option<String>, // Stored in keyring, not here
    pub endpoint: Option<String>,
    pub model: Option<String>,
    pub enabled: bool,
}

fn default_source_language() -> String {
    "auto".to_string()
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HotkeyConfig {
    pub bindings: HashMap<HotkeyAction, String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct OcrConfig {
    pub engine: OcrEngine,
    pub tesseract: TesseractConfig,
    pub paddleocr: PaddleOcrConfig,
    pub languages: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum OcrEngine {
    Tesseract,
    PaddleOcr,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TesseractConfig {
    pub data_path: Option<PathBuf>,
    pub config_args: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct PaddleOcrConfig {
    pub model_dir: Option<PathBuf>,
    pub use_gpu: bool,
    pub det_model: String,
    pub rec_model: String,
    pub cls_model: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct UiConfig {
    pub popup_position: PopupPosition,
    pub popup_width: u32,
    pub popup_max_height: u32,
    pub font_size: u32,
    pub opacity: f32,
    pub show_original_text: bool,
    pub auto_hide_delay_ms: u32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub enum PopupPosition {
    NearCursor,
    TopCenter,
    BottomCenter,
    Fixed(i32, i32),
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct AdvancedConfig {
    pub log_level: String,
    pub proxy: Option<String>,
    pub experimental_features: HashMap<String, bool>,
}

impl Default for AppConfig {
    fn default() -> Self {
        let mut hotkeys = HashMap::new();
        hotkeys.insert(HotkeyAction::Translate, "<Primary><Shift>T".to_string());
        hotkeys.insert(HotkeyAction::ToggleLive, "<Primary><Shift>L".to_string());
        hotkeys.insert(HotkeyAction::ToggleButton, "<Primary><Shift>B".to_string());
        hotkeys.insert(HotkeyAction::OpenSettings, "<Primary><Shift>S".to_string());

        let mut providers = HashMap::new();
        // Only MyMemory is enabled by default (works without API key)
        // Other providers are disabled until user configures API keys
        providers.insert(
            "deepl".to_string(),
            ProviderConfig {
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
            },
        );
        providers.insert(
            "google".to_string(),
            ProviderConfig {
                api_key: None,
                endpoint: None,
                model: None,
                enabled: false,
            },
        );
        providers.insert(
            "microsoft".to_string(),
            ProviderConfig {
                api_key: None,
                endpoint: None,
                model: None,
                enabled: false,
            },
        );
        providers.insert(
            "deeplx".to_string(),
            ProviderConfig {
                api_key: None,
                endpoint: Some("http://localhost:1188".to_string()),
                model: None,
                enabled: false,
            },
        );
        providers.insert(
            "mymemory".to_string(),
            ProviderConfig {
                api_key: None,
                endpoint: None,
                model: None,
                enabled: true,
            },
        );

        Self {
            general: GeneralConfig {
                source_language: default_source_language(),
                target_language: "en".to_string(),
                auto_detect_source: true,
                start_on_login: false,
                start_minimized: true,
                check_updates: true,
                theme: Theme::System,
            },
            translation: TranslationConfig {
                provider: "deepl".to_string(),
                providers,
                chunk_size: 4500,
                timeout_secs: 30,
                retry_count: 3,
                cache_enabled: true,
                cache_ttl_days: 30,
            },
            hotkeys: HotkeyConfig { bindings: hotkeys },
            ocr: OcrConfig {
                engine: OcrEngine::Tesseract,
                tesseract: TesseractConfig {
                    data_path: None,
                    config_args: vec![],
                },
                paddleocr: PaddleOcrConfig {
                    model_dir: None,
                    use_gpu: false,
                    det_model: "det.onnx".to_string(),
                    rec_model: "rec.onnx".to_string(),
                    cls_model: "cls.onnx".to_string(),
                },
                languages: vec!["eng".to_string(), "chi_sim".to_string()],
            },
            ui: UiConfig {
                popup_position: PopupPosition::NearCursor,
                popup_width: 400,
                popup_max_height: 300,
                font_size: 13,
                opacity: 0.95,
                show_original_text: true,
                auto_hide_delay_ms: 5000,
            },
            advanced: AdvancedConfig {
                log_level: "info".to_string(),
                proxy: None,
                experimental_features: HashMap::new(),
            },
            custom_config_path: None,
        }
    }
}

impl AppConfig {
    pub fn config_dir() -> CoreResult<PathBuf> {
        // Allow override via environment variable for testing
        if let Ok(dir) = std::env::var("FLUENTREAD_CONFIG_DIR") {
            return Ok(PathBuf::from(dir));
        }
        ProjectDirs::from("org", "fluentread", "fluentread")
            .map(|dirs| dirs.config_dir().to_path_buf())
            .ok_or_else(|| {
                crate::CoreError::Config("Could not determine config directory".to_string())
            })
    }

    pub fn data_dir() -> CoreResult<PathBuf> {
        ProjectDirs::from("org", "fluentread", "fluentread")
            .map(|dirs| dirs.data_dir().to_path_buf())
            .ok_or_else(|| {
                crate::CoreError::Config("Could not determine data directory".to_string())
            })
    }

    pub fn config_path() -> CoreResult<PathBuf> {
        Ok(Self::config_dir()?.join("config.toml"))
    }

    pub fn load() -> CoreResult<Self> {
        let path = Self::config_path()?;
        if path.exists() {
            let content = std::fs::read_to_string(&path)?;
            Ok(toml::from_str(&content)?)
        } else {
            Ok(Self::default())
        }
    }

    pub fn save(&self) -> CoreResult<()> {
        let path = Self::config_path()?;
        std::fs::create_dir_all(path.parent().unwrap())?;
        let content = toml::to_string_pretty(self)?;
        std::fs::write(path, content)?;
        Ok(())
    }

    pub fn export_json(&self) -> CoreResult<String> {
        Ok(serde_json::to_string_pretty(self)?)
    }

    pub fn import_json(json: &str) -> CoreResult<Self> {
        Ok(serde_json::from_str(json)?)
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TargetLanguage {
    pub code: String,
    pub name: String,
    pub native_name: String,
}

impl TargetLanguage {
    pub fn all() -> Vec<Self> {
        vec![
            Self {
                code: "en".to_string(),
                name: "English".to_string(),
                native_name: "English".to_string(),
            },
            Self {
                code: "zh".to_string(),
                name: "Chinese (Simplified)".to_string(),
                native_name: "中文(简体)".to_string(),
            },
            Self {
                code: "zh-TW".to_string(),
                name: "Chinese (Traditional)".to_string(),
                native_name: "中文(繁體)".to_string(),
            },
            Self {
                code: "ja".to_string(),
                name: "Japanese".to_string(),
                native_name: "日本語".to_string(),
            },
            Self {
                code: "ko".to_string(),
                name: "Korean".to_string(),
                native_name: "한국어".to_string(),
            },
            Self {
                code: "fr".to_string(),
                name: "French".to_string(),
                native_name: "Français".to_string(),
            },
            Self {
                code: "de".to_string(),
                name: "German".to_string(),
                native_name: "Deutsch".to_string(),
            },
            Self {
                code: "es".to_string(),
                name: "Spanish".to_string(),
                native_name: "Español".to_string(),
            },
            Self {
                code: "it".to_string(),
                name: "Italian".to_string(),
                native_name: "Italiano".to_string(),
            },
            Self {
                code: "pt".to_string(),
                name: "Portuguese".to_string(),
                native_name: "Português".to_string(),
            },
            Self {
                code: "ru".to_string(),
                name: "Russian".to_string(),
                native_name: "Русский".to_string(),
            },
            Self {
                code: "ar".to_string(),
                name: "Arabic".to_string(),
                native_name: "العربية".to_string(),
            },
            Self {
                code: "hi".to_string(),
                name: "Hindi".to_string(),
                native_name: "हिन्दी".to_string(),
            },
            Self {
                code: "tr".to_string(),
                name: "Turkish".to_string(),
                native_name: "Türkçe".to_string(),
            },
            Self {
                code: "vi".to_string(),
                name: "Vietnamese".to_string(),
                native_name: "Tiếng Việt".to_string(),
            },
            Self {
                code: "th".to_string(),
                name: "Thai".to_string(),
                native_name: "ไทย".to_string(),
            },
            Self {
                code: "pl".to_string(),
                name: "Polish".to_string(),
                native_name: "Polski".to_string(),
            },
            Self {
                code: "nl".to_string(),
                name: "Dutch".to_string(),
                native_name: "Nederlands".to_string(),
            },
            Self {
                code: "id".to_string(),
                name: "Indonesian".to_string(),
                native_name: "Bahasa Indonesia".to_string(),
            },
            Self {
                code: "auto".to_string(),
                name: "Auto-detect".to_string(),
                native_name: "Auto-detect".to_string(),
            },
        ]
    }

    pub fn from_code(code: &str) -> Option<Self> {
        Self::all().into_iter().find(|l| l.code == code)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn missing_source_language_defaults_to_auto() {
        let mut value = serde_json::to_value(AppConfig::default()).unwrap();
        value["general"]
            .as_object_mut()
            .unwrap()
            .remove("source_language");

        let config: AppConfig = serde_json::from_value(value).unwrap();

        assert_eq!(config.general.source_language, "auto");
    }

    #[test]
    fn provider_api_keys_are_never_serialized() {
        let mut config = AppConfig::default();
        config
            .translation
            .providers
            .get_mut("deepl")
            .unwrap()
            .api_key = Some("must-not-be-written".to_string());

        let serialized = toml::to_string(&config).unwrap();
        assert!(!serialized.contains("must-not-be-written"));

        let loaded: AppConfig = toml::from_str(&serialized).unwrap();
        assert_eq!(loaded.translation.providers["deepl"].api_key, None);
    }
}
