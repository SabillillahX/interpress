//! /home/brown-mayers/Documents/kerjaan/FluentRead/crates/fluentread-core/src/text.rs
//! Text block processing: merging, ordering, deduplication, filtering

use crate::language::{normalize_language_code, HeuristicDetector, LanguageDetector};
use crate::CoreResult;
use serde::{Deserialize, Serialize};
use std::collections::HashMap;
use std::sync::Arc;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct TextBlock {
    pub id: String,
    pub text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub bounds: TextBounds,
    pub confidence: f32,
    pub source: TextSource,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub struct TextBounds {
    pub x: i32,
    pub y: i32,
    pub width: u32,
    pub height: u32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TextSource {
    Atspi,
    Ocr,
    Clipboard,
    Selection,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct TranslationResult {
    pub block_id: String,
    pub original_text: String,
    pub translated_text: String,
    pub source_lang: String,
    pub target_lang: String,
    pub provider: String,
    pub cached: bool,
}

/// Text processor for merging, ordering, filtering
pub struct TextProcessor {
    detector: Arc<dyn LanguageDetector>,
    min_text_length: usize,
    max_text_length: usize,
    merge_distance: i32,
}

impl Default for TextProcessor {
    fn default() -> Self {
        Self {
            detector: Arc::new(HeuristicDetector::default()),
            min_text_length: 2,
            max_text_length: 5000,
            merge_distance: 20,
        }
    }
}

impl TextProcessor {
    pub fn new(detector: Arc<dyn LanguageDetector>) -> Self {
        Self {
            detector,
            ..Default::default()
        }
    }

    pub fn with_merge_distance(mut self, distance: i32) -> Self {
        self.merge_distance = distance;
        self
    }

    /// Process raw text blocks: merge nearby, filter, deduplicate
    pub fn process(&self, blocks: Vec<TextBlock>, target_lang: &str) -> CoreResult<Vec<TextBlock>> {
        let mut blocks = blocks;

        // 1. Filter by length
        blocks.retain(|b| {
            b.text.len() >= self.min_text_length && b.text.len() <= self.max_text_length
        });

        // 2. Detect language for blocks without source_lang
        for block in &mut blocks {
            if block.source_lang.is_empty() || block.source_lang == "auto" {
                block.source_lang = self.detector.detect(&block.text)?;
            }
            block.source_lang = normalize_language_code(&block.source_lang);
        }

        // 3. Skip target language text
        blocks.retain(|b| b.source_lang != target_lang);

        // 4. Deduplicate by text content
        blocks = self.deduplicate(blocks);

        // 5. Merge nearby blocks (same line, close proximity)
        blocks = self.merge_nearby(blocks);

        // 6. Sort by reading order (top-to-bottom, left-to-right)
        blocks.sort_by(|a, b| {
            a.bounds
                .y
                .cmp(&b.bounds.y)
                .then_with(|| a.bounds.x.cmp(&b.bounds.x))
        });

        // 7. Assign stable IDs
        for (i, block) in blocks.iter_mut().enumerate() {
            block.id = format!("block_{}", i);
            block.target_lang = target_lang.to_string();
        }

        Ok(blocks)
    }

    fn deduplicate(&self, blocks: Vec<TextBlock>) -> Vec<TextBlock> {
        let mut seen = HashMap::new();
        let mut result = Vec::new();

        for block in blocks {
            let key = (block.text.clone(), block.source_lang.clone());
            if !seen.contains_key(&key) {
                seen.insert(key, true);
                result.push(block);
            }
        }

        result
    }

    fn merge_nearby(&self, mut blocks: Vec<TextBlock>) -> Vec<TextBlock> {
        if blocks.len() <= 1 {
            return blocks;
        }

        blocks.sort_by(|a, b| {
            a.bounds
                .y
                .cmp(&b.bounds.y)
                .then_with(|| a.bounds.x.cmp(&b.bounds.x))
        });

        let mut merged = Vec::new();
        let mut current = blocks.remove(0);

        for block in blocks {
            if self.should_merge(&current, &block) {
                current = self.merge_blocks(current, block);
            } else {
                merged.push(current);
                current = block;
            }
        }
        merged.push(current);

        merged
    }

    fn should_merge(&self, a: &TextBlock, b: &TextBlock) -> bool {
        // Same source language
        if a.source_lang != b.source_lang {
            return false;
        }

        // Similar vertical position (same line)
        let vertical_overlap = (a.bounds.y as i32 - b.bounds.y as i32).abs() <= self.merge_distance;
        if !vertical_overlap {
            return false;
        }

        // Horizontal proximity
        let a_right = a.bounds.x + a.bounds.width as i32;
        let b_left = b.bounds.x;
        let horizontal_gap = b_left - a_right;
        horizontal_gap >= 0 && horizontal_gap <= self.merge_distance
    }

    fn merge_blocks(&self, mut a: TextBlock, b: TextBlock) -> TextBlock {
        // Merge bounds
        let left = a.bounds.x.min(b.bounds.x);
        let top = a.bounds.y.min(b.bounds.y);
        let right = (a.bounds.x + a.bounds.width as i32).max(b.bounds.x + b.bounds.width as i32);
        let bottom = (a.bounds.y + a.bounds.height as i32).max(b.bounds.y + b.bounds.height as i32);

        a.bounds = TextBounds {
            x: left,
            y: top,
            width: (right - left) as u32,
            height: (bottom - top) as u32,
        };

        // Merge text with space
        if !a.text.ends_with(' ') && !b.text.starts_with(' ') {
            a.text.push(' ');
        }
        a.text.push_str(&b.text);

        // Average confidence
        a.confidence = (a.confidence + b.confidence) / 2.0;

        a
    }
}

/// Chunk text for translation provider limits
pub fn chunk_for_provider(text: &str, provider: &str, max_chars: usize) -> Vec<String> {
    let limit = match provider {
        "google" => 4500,
        "deeplx" => 1500,
        "mymemory" => 450,
        "deepl" => 5000,
        "microsoft" => 5000,
        _ => max_chars,
    };

    let limit = limit.min(max_chars);

    if text.len() <= limit {
        return vec![text.to_string()];
    }

    // Split by sentences first
    let sentences: Vec<&str> = text
        .split(&['.', '!', '?', '。', '！', '？'][..])
        .map(|s| s.trim())
        .filter(|s| !s.is_empty())
        .collect();

    let mut chunks = Vec::new();
    let mut current = String::new();

    for sentence in sentences {
        if current.len() + sentence.len() + 1 > limit {
            if !current.is_empty() {
                chunks.push(current);
                current = String::new();
            }
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(sentence);
    }

    if !current.is_empty() {
        chunks.push(current);
    }

    // If any chunk still too long, split by words
    chunks
        .into_iter()
        .flat_map(|chunk| {
            if chunk.len() <= limit {
                vec![chunk]
            } else {
                split_by_words(&chunk, limit)
            }
        })
        .collect()
}

fn split_by_words(text: &str, limit: usize) -> Vec<String> {
    let words: Vec<&str> = text.split_whitespace().collect();
    let mut chunks = Vec::new();
    let mut current = String::new();

    for word in words {
        if current.len() + word.len() + 1 > limit {
            if !current.is_empty() {
                chunks.push(current);
                current = String::new();
            }
        }
        if !current.is_empty() {
            current.push(' ');
        }
        current.push_str(word);
    }

    if !current.is_empty() {
        chunks.push(current);
    }

    chunks
}

/// Generate cache key for translation
pub fn cache_key(source_lang: &str, target_lang: &str, text: &str) -> String {
    use std::collections::hash_map::DefaultHasher;
    use std::hash::{Hash, Hasher};

    let mut hasher = DefaultHasher::new();
    source_lang.hash(&mut hasher);
    target_lang.hash(&mut hasher);
    text.hash(&mut hasher);
    format!("{:x}", hasher.finish())
}
