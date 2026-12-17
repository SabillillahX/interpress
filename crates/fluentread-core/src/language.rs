//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/language.rs
//! Language detection and handling

use crate::CoreResult;
use std::collections::HashMap;

/// Language detector trait - can be implemented with different backends
pub trait LanguageDetector: Send + Sync {
    fn detect(&self, text: &str) -> CoreResult<String>;
    fn detect_batch(&self, texts: &[&str]) -> CoreResult<Vec<String>>;
    fn is_target_language(&self, text: &str, target_lang: &str) -> CoreResult<bool>;
}

/// Simple heuristic language detector (fallback)
pub struct HeuristicDetector {
    // Common words for each language
    language_markers: HashMap<String, Vec<&'static str>>,
}

impl Default for HeuristicDetector {
    fn default() -> Self {
        let mut markers = HashMap::new();
        markers.insert(
            "en".to_string(),
            vec![
                "the", "and", "is", "to", "of", "a", "in", "that", "it", "for",
                "hello", "world", "hello", "world", "you", "i", "we", "they",
                "he", "she", "this", "have", "has", "had", "do", "does", "did",
                "will", "would", "can", "could", "should", "may", "might", "must",
            ],
        );
        markers.insert(
            "zh".to_string(),
            vec!["的", "一", "是", "在", "不", "了", "有", "和", "人", "这"],
        );
        markers.insert(
            "ja".to_string(),
            vec!["の", "に", "は", "を", "た", "が", "で", "て", "と", "し"],
        );
        markers.insert(
            "ko".to_string(),
            vec![
                "이", "가", "을", "를", "은", "는", "에", "에서", "하고", "이다",
            ],
        );
        markers.insert(
            "fr".to_string(),
            vec![
                "le", "la", "et", "est", "un", "une", "de", "à", "les", "des",
            ],
        );
        markers.insert(
            "de".to_string(),
            vec![
                "der", "die", "und", "ist", "ein", "eine", "in", "den", "von", "zu",
            ],
        );
        markers.insert(
            "es".to_string(),
            vec!["el", "la", "y", "es", "un", "una", "de", "en", "los", "las"],
        );
        markers.insert(
            "ru".to_string(),
            vec!["и", "в", "не", "на", "я", "что", "то", "он", "но", "да"],
        );
        markers.insert(
            "ar".to_string(),
            vec![
                "ال", "في", "من", "إلى", "على", "أن", "هذا", "هذه", "التي", "كان",
            ],
        );
        Self {
            language_markers: markers,
        }
    }
}

impl LanguageDetector for HeuristicDetector {
    fn detect(&self, text: &str) -> CoreResult<String> {
        let trimmed = text.trim();
        if trimmed.is_empty() {
            return Ok("unknown".to_string());
        }

        // Check if text contains CJK characters (no whitespace separation)
        let has_cjk = trimmed.chars().any(|c| {
            let code = c as u32;
            // CJK Unified Ideographs, Hiragana, Katakana, Hangul
            (0x4E00..=0x9FFF).contains(&code)
                || (0x3040..=0x309F).contains(&code)
                || (0x30A0..=0x30FF).contains(&code)
                || (0xAC00..=0xD7AF).contains(&code)
        });

        let mut scores = HashMap::new();

        if has_cjk {
            // For CJK text, check character-level markers
            for (lang, markers) in &self.language_markers {
                let score = trimmed
                    .chars()
                    .filter(|c| markers.contains(&c.to_string().as_str()))
                    .count();
                scores.insert(lang, score);
            }
        } else {
            // For non-CJK text, use word-level matching
            let words: Vec<&str> = trimmed.split_whitespace().collect();
            if words.is_empty() {
                return Ok("unknown".to_string());
            }
            for (lang, markers) in &self.language_markers {
                let score = words
                    .iter()
                    .filter(|w| markers.contains(&w.to_lowercase().as_str()))
                    .count();
                scores.insert(lang, score);
            }
        }

        let best = scores
            .into_iter()
            .max_by_key(|(_, score)| *score)
            .map(|(lang, score)| (lang.clone(), score));

        // If no markers matched (max score is 0), return unknown
        match best {
            Some((lang, score)) if score > 0 => Ok(lang),
            _ => Ok("unknown".to_string()),
        }
    }

    fn detect_batch(&self, texts: &[&str]) -> CoreResult<Vec<String>> {
        texts.iter().map(|t| self.detect(t)).collect()
    }

    fn is_target_language(&self, text: &str, target_lang: &str) -> CoreResult<bool> {
        let detected = self.detect(text)?;
        Ok(detected == target_lang || detected == "unknown")
    }
}

/// Language code normalization
pub fn normalize_language_code(code: &str) -> String {
    match code.to_lowercase().as_str() {
        "zh-cn" | "zh-hans" | "chinese" | "chinese_simplified" => "zh".to_string(),
        "zh-tw" | "zh-hant" | "chinese_traditional" => "zh-TW".to_string(),
        "ja" | "japanese" => "ja".to_string(),
        "ko" | "korean" => "ko".to_string(),
        "en" | "english" => "en".to_string(),
        "fr" | "french" => "fr".to_string(),
        "de" | "german" => "de".to_string(),
        "es" | "spanish" => "es".to_string(),
        "it" | "italian" => "it".to_string(),
        "pt" | "portuguese" => "pt".to_string(),
        "ru" | "russian" => "ru".to_string(),
        "ar" | "arabic" => "ar".to_string(),
        "hi" | "hindi" => "hi".to_string(),
        "tr" | "turkish" => "tr".to_string(),
        "vi" | "vietnamese" => "vi".to_string(),
        "th" | "thai" => "th".to_string(),
        "pl" | "polish" => "pl".to_string(),
        "nl" | "dutch" => "nl".to_string(),
        "id" | "indonesian" => "id".to_string(),
        _ => code.to_lowercase(),
    }
}

/// Provider-specific language codes
pub fn provider_language_code(provider: &str, code: &str) -> String {
    let normalized = normalize_language_code(code);
    match provider {
        "deepl" => match normalized.as_str() {
            "zh" => "ZH".to_string(),
            "zh-TW" => "ZH".to_string(), // DeepL uses ZH for both
            _ => normalized.to_uppercase(),
        },
        "google" => normalized,
        "microsoft" => normalized,
        "deeplx" => normalized,
        "mymemory" => match normalized.as_str() {
            "zh" => "zh-CN".to_string(),
            "zh-TW" => "zh-TW".to_string(),
            _ => normalized,
        },
        _ => normalized,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_heuristic_detector_english() {
        let detector = HeuristicDetector::default();
        let result = detector
            .detect("the quick brown fox jumps over the lazy dog")
            .unwrap();
        assert_eq!(result, "en");
    }

    #[test]
    fn test_heuristic_detector_chinese() {
        let detector = HeuristicDetector::default();
        let result = detector.detect("这是一个中文句子").unwrap();
        assert_eq!(result, "zh");
    }

    #[test]
    fn test_heuristic_detector_japanese() {
        let detector = HeuristicDetector::default();
        let result = detector.detect("これは日本語の文章です").unwrap();
        assert_eq!(result, "ja");
    }

    #[test]
    fn test_heuristic_detector_korean() {
        let detector = HeuristicDetector::default();
        let result = detector.detect("이것은 한국어 문장입니다").unwrap();
        assert_eq!(result, "ko");
    }

    #[test]
    fn test_heuristic_detector_unknown() {
        let detector = HeuristicDetector::default();
        let result = detector.detect("xyz abc def").unwrap();
        assert_eq!(result, "unknown");
    }

    #[test]
    fn test_heuristic_detector_empty() {
        let detector = HeuristicDetector::default();
        let result = detector.detect("").unwrap();
        assert_eq!(result, "unknown");
    }

    #[test]
    fn test_heuristic_detector_batch() {
        let detector = HeuristicDetector::default();
        let texts = ["hello world", "这是中文", "こんにちは"];
        let results = detector.detect_batch(&texts).unwrap();
        assert_eq!(results, vec!["en", "zh", "ja"]);
    }

    #[test]
    fn test_heuristic_detector_is_target_language() {
        let detector = HeuristicDetector::default();
        assert!(detector.is_target_language("hello world", "en").unwrap());
        assert!(!detector.is_target_language("hello world", "zh").unwrap());
        assert!(detector.is_target_language("xyz", "en").unwrap()); // unknown matches any
    }

    #[test]
    fn test_normalize_language_code_chinese_variants() {
        assert_eq!(normalize_language_code("zh-CN"), "zh");
        assert_eq!(normalize_language_code("zh-Hans"), "zh");
        assert_eq!(normalize_language_code("chinese"), "zh");
        assert_eq!(normalize_language_code("chinese_simplified"), "zh");
        assert_eq!(normalize_language_code("zh-TW"), "zh-TW");
        assert_eq!(normalize_language_code("zh-Hant"), "zh-TW");
        assert_eq!(normalize_language_code("chinese_traditional"), "zh-TW");
    }

    #[test]
    fn test_normalize_language_code_common() {
        assert_eq!(normalize_language_code("EN"), "en");
        assert_eq!(normalize_language_code("English"), "en");
        assert_eq!(normalize_language_code("JA"), "ja");
        assert_eq!(normalize_language_code("Japanese"), "ja");
        assert_eq!(normalize_language_code("KO"), "ko");
        assert_eq!(normalize_language_code("FR"), "fr");
        assert_eq!(normalize_language_code("DE"), "de");
        assert_eq!(normalize_language_code("ES"), "es");
    }

    #[test]
    fn test_normalize_language_code_unknown() {
        assert_eq!(normalize_language_code("xx"), "xx");
        assert_eq!(normalize_language_code("XYZ"), "xyz");
    }

    #[test]
    fn test_provider_language_code_deepl() {
        assert_eq!(provider_language_code("deepl", "en"), "EN");
        assert_eq!(provider_language_code("deepl", "zh"), "ZH");
        assert_eq!(provider_language_code("deepl", "zh-TW"), "ZH");
        assert_eq!(provider_language_code("deepl", "ja"), "JA");
    }

    #[test]
    fn test_provider_language_code_google() {
        assert_eq!(provider_language_code("google", "en"), "en");
        assert_eq!(provider_language_code("google", "zh"), "zh");
        assert_eq!(provider_language_code("google", "zh-TW"), "zh-TW");
    }

    #[test]
    fn test_provider_language_code_microsoft() {
        assert_eq!(provider_language_code("microsoft", "en"), "en");
        assert_eq!(provider_language_code("microsoft", "zh"), "zh");
    }

    #[test]
    fn test_provider_language_code_deeplx() {
        assert_eq!(provider_language_code("deeplx", "en"), "en");
        assert_eq!(provider_language_code("deeplx", "zh"), "zh");
    }

    #[test]
    fn test_provider_language_code_mymemory() {
        assert_eq!(provider_language_code("mymemory", "en"), "en");
        assert_eq!(provider_language_code("mymemory", "zh"), "zh-CN");
        assert_eq!(provider_language_code("mymemory", "zh-TW"), "zh-TW");
    }

    #[test]
    fn test_provider_language_code_unknown_provider() {
        assert_eq!(provider_language_code("unknown", "en"), "en");
        assert_eq!(provider_language_code("unknown", "zh"), "zh");
    }
}
