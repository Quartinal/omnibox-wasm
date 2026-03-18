use crate::index::InMemoryIndex;
use crate::input::{AutocompleteInput, InputType};
use crate::scorer::ScoredMatch;
use crate::shortcuts::{ShortcutsProvider, ShortcutMatch};
use crate::tokenizer::token_texts;
use std::collections::HashSet;

const MAX_MATCHES: usize = 8;

#[derive(Debug, Clone)]
pub enum ProviderType { HistoryQuick, Shortcuts }

#[derive(Debug, Clone)]
pub struct AutocompleteMatch {
    pub url: String,
    pub display_title: String,
    pub relevance: i32,
    pub inline_completion: Option<String>,
    pub provider: ProviderType,
    pub url_match_positions: Vec<(usize, usize)>,
    pub title_match_positions: Vec<(usize, usize)>,
}

#[derive(Debug)]
pub struct AutocompleteResult {
    pub matches: Vec<AutocompleteMatch>,
    pub input_type: InputType,
}

pub struct AutocompleteController {
    history_index:      InMemoryIndex,
    shortcuts_provider: ShortcutsProvider,
}

impl AutocompleteController {
    pub fn new(history_index: InMemoryIndex, shortcuts_provider: ShortcutsProvider) -> Self {
        Self { history_index, shortcuts_provider }
    }

    pub fn start(&self, raw_input: &str) -> AutocompleteResult {
        let input = AutocompleteInput::parse(raw_input);
        let input_type = input.input_type.clone();

        if input.text.is_empty() {
            return AutocompleteResult { matches: Vec::new(), input_type };
        }

        let terms = token_texts(&input.canonicalized);
        if terms.is_empty() {
            return AutocompleteResult { matches: Vec::new(), input_type };
        }

        let history_matches  = self.history_index.query(&terms, MAX_MATCHES);
        let shortcut_matches = self.shortcuts_provider.get_matches(&input.canonicalized, MAX_MATCHES);

        let mut all: Vec<AutocompleteMatch> = Vec::new();

        for m in history_matches {
            all.push(from_history(m));
        }
        for s in shortcut_matches {
            all.push(from_shortcut(s));
        }

        all.sort_unstable_by(|a, b| b.relevance.cmp(&a.relevance));
        let mut seen: HashSet<String> = HashSet::new();
        let matches: Vec<AutocompleteMatch> = all
            .into_iter()
            .filter(|m| seen.insert(canonical_url_key(&m.url)))
            .take(MAX_MATCHES)
            .collect();

        AutocompleteResult { matches, input_type }
    }

    pub fn history_size(&self) -> usize {
        self.history_index.entry_count()
    }
}

fn from_history(m: ScoredMatch) -> AutocompleteMatch {
    AutocompleteMatch {
        url: m.url,
        display_title: m.title,
        relevance: m.relevance,
        inline_completion: m.inline_completion,
        provider: ProviderType::HistoryQuick,
        url_match_positions: m.url_match_positions,
        title_match_positions: m.title_match_positions,
    }
}

fn from_shortcut(s: ShortcutMatch) -> AutocompleteMatch {
    AutocompleteMatch {
        url: s.url,
        display_title: s.contents,
        relevance: s.relevance,
        inline_completion: None,
        provider: ProviderType::Shortcuts,
        url_match_positions: s.match_positions,
        title_match_positions: Vec::new(),
    }
}

fn canonical_url_key(url: &str) -> String {
    let mut s = url.to_lowercase();
    for prefix in &["https://", "http://", "ftp://"] {
        if s.starts_with(prefix) { s = s[prefix.len()..].to_string(); break; }
    }
    if s.starts_with("www.") { s = s[4..].to_string(); }
    s = s.split('#').next().unwrap_or(&s).to_string();
    s.trim_end_matches('/').to_string()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scorer::HistoryEntry;
    use crate::shortcuts::Shortcut;

    fn make_controller(entries: Vec<HistoryEntry>, shortcuts: Vec<Shortcut>) -> AutocompleteController {
        AutocompleteController::new(
            InMemoryIndex::build(entries),
            ShortcutsProvider::new(shortcuts),
        )
    }

    fn entry(url: &str, title: &str, typed: u32) -> HistoryEntry {
        HistoryEntry { url: url.into(), title: title.into(),
                       typed_count: typed, visit_count: 10, days_since_last_visit: 1.0 }
    }

    fn shortcut(input: &str, url: &str) -> Shortcut {
        Shortcut { input_text: input.into(), destination_url: url.into(),
                   contents: format!("{url} — title"), number_of_hits: 3, days_since_last_used: 2.0 }
    }

    #[test]
    fn empty_input_returns_empty() {
        let c = make_controller(vec![entry("https://github.com", "GitHub", 1)], vec![]);
        assert!(c.start("").matches.is_empty());
    }

    #[test]
    fn basic_history_query() {
        let c = make_controller(vec![entry("https://github.com", "GitHub", 2)], vec![]);
        let r = c.start("github");
        assert!(!r.matches.is_empty());
        assert!(r.matches[0].url.contains("github"));
    }

    #[test]
    fn deduplication_across_providers() {
        let c = make_controller(
            vec![entry("https://github.com", "GitHub", 5)],
            vec![shortcut("github", "https://github.com")],
        );
        let r = c.start("github");
        let urls: Vec<&str> = r.matches.iter().map(|m| m.url.as_str()).collect();
        let unique: HashSet<&str> = urls.iter().copied().collect();
        assert_eq!(urls.len(), unique.len(), "duplicate URLs found: {urls:?}");
    }

    #[test]
    fn dedup_http_vs_https_same_host() {
        let c = make_controller(vec![
            entry("https://github.com", "GitHub HTTPS", 5),
            entry("http://github.com",  "GitHub HTTP",  1),
        ], vec![]);
        let r = c.start("github");
        assert_eq!(r.matches.len(), 1);
    }

    #[test]
    fn max_matches_respected() {
        let entries: Vec<HistoryEntry> = (0..20)
            .map(|i| entry(&format!("https://github.com/rust{i}"), &format!("Rust {i}"), 1))
            .collect();
        let c = make_controller(entries, vec![]);
        let r = c.start("rust");
        assert!(r.matches.len() <= MAX_MATCHES);
    }

    #[test]
    fn sorted_by_relevance() {
        let c = make_controller(vec![
            entry("https://github.com/rust-lang/rust", "Rust", 10),
            entry("https://docs.rs/rustdoc", "Rustdoc", 1),
        ], vec![]);
        let r = c.start("rust");
        let relevances: Vec<i32> = r.matches.iter().map(|m| m.relevance).collect();
        let mut sorted = relevances.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(relevances, sorted);
    }

    #[test]
    fn url_input_classified_correctly() {
        let c = make_controller(vec![], vec![]);
        assert!(matches!(c.start("github.com").input_type, InputType::Url));
        assert!(matches!(c.start("rust wasm").input_type, InputType::Query));
    }
}
