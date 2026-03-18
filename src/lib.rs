use wasm_bindgen::prelude::*;
use serde::{Serialize};

mod controller;
mod index;
mod input;
mod scorer;
mod shortcuts;
mod tokenizer;

use controller::{AutocompleteController, ProviderType};
use index::InMemoryIndex;
use input::InputType;
use scorer::HistoryEntry;
use shortcuts::{Shortcut, ShortcutsProvider};
use tokenizer::token_texts;

#[derive(Serialize)]
struct JsMatch {
    url: String,
    title: String,
    relevance: i32,
    provider: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    inline_completion: Option<String>,
    url_match_positions: Vec<[usize; 2]>,
    title_match_positions: Vec<[usize; 2]>,
}

#[derive(Serialize)]
struct JsClassification {
    input_type: &'static str,
    canonicalized: String,
    tokens: Vec<String>,
}

#[wasm_bindgen]
pub struct OmniboxEngine {
    controller: AutocompleteController,
}

#[wasm_bindgen]
impl OmniboxEngine {
    #[wasm_bindgen(constructor)]
    pub fn new(history_json: &str, shortcuts_json: &str) -> Result<OmniboxEngine, JsValue> {
        let entries: Vec<HistoryEntry> = serde_json::from_str(history_json)
            .map_err(|e| JsValue::from_str(&format!("history JSON error: {e}")))?;
        let shortcuts: Vec<Shortcut> = serde_json::from_str(shortcuts_json)
            .map_err(|e| JsValue::from_str(&format!("shortcuts JSON error: {e}")))?;

        let index = InMemoryIndex::build(entries);
        let shortcuts_provider = ShortcutsProvider::new(shortcuts);
        let controller = AutocompleteController::new(index, shortcuts_provider);

        Ok(OmniboxEngine { controller })
    }

    #[wasm_bindgen]
    pub fn query(&self, input: &str, max_results: usize) -> String {
        let max = max_results.min(8);
        let result = self.controller.start(input);

        let js_matches: Vec<JsMatch> = result.matches.into_iter()
            .take(max)
            .map(|m| JsMatch {
                url: m.url,
                title: m.display_title,
                relevance: m.relevance,
                provider: match m.provider {
                    ProviderType::HistoryQuick => "history",
                    ProviderType::Shortcuts    => "shortcuts",
                },
                inline_completion: m.inline_completion,
                url_match_positions: m.url_match_positions
                    .into_iter().map(|(s, e)| [s, e]).collect(),
                title_match_positions: m.title_match_positions
                    .into_iter().map(|(s, e)| [s, e]).collect(),
            })
            .collect();

        serde_json::to_string(&js_matches).unwrap_or_else(|_| "[]".to_string())
    }

    #[wasm_bindgen]
    pub fn classify_input(&self, input: &str) -> String {
        let parsed = input::AutocompleteInput::parse(input);
        let tokens = token_texts(&parsed.canonicalized);
        let classification = JsClassification {
            input_type: match parsed.input_type {
                InputType::Url     => "url",
                InputType::Query   => "query",
                InputType::Unknown => "unknown",
            },
            canonicalized: parsed.canonicalized,
            tokens,
        };
        serde_json::to_string(&classification).unwrap_or_default()
    }

    #[wasm_bindgen]
    pub fn tokenize(&self, text: &str) -> String {
        let tokens = token_texts(text);
        serde_json::to_string(&tokens).unwrap_or_else(|_| "[]".to_string())
    }

    #[wasm_bindgen]
    pub fn history_size(&self) -> usize {
        self.controller.history_size()
    }
}

#[wasm_bindgen]
pub fn tokenize_text(text: &str) -> String {
    let tokens = token_texts(text);
    serde_json::to_string(&tokens).unwrap_or_else(|_| "[]".to_string())
}

#[wasm_bindgen]
pub fn classify_input_type(raw: &str) -> String {
    match input::AutocompleteInput::parse(raw).input_type {
        InputType::Url     => "url".to_string(),
        InputType::Query   => "query".to_string(),
        InputType::Unknown => "unknown".to_string(),
    }
}
