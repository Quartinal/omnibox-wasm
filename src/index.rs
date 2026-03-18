use crate::scorer::{score_entry, HistoryEntry, ScoredMatch};
use crate::tokenizer::token_texts;
use std::collections::HashMap;

const MAX_CANDIDATES_TO_SCORE: usize = 500;

pub struct InMemoryIndex {
    entries: Vec<HistoryEntry>,
    prefix_index: HashMap<String, Vec<usize>>,
}

impl InMemoryIndex {
    pub fn build(entries: Vec<HistoryEntry>) -> Self {
        let mut prefix_index: HashMap<String, Vec<usize>> = HashMap::new();

        for (id, entry) in entries.iter().enumerate() {
            let url_words   = token_texts(&entry.url.to_lowercase());
            let title_words = token_texts(&entry.title.to_lowercase());

            let mut words: Vec<String> = url_words.into_iter().chain(title_words).collect();
            words.sort_unstable();
            words.dedup();

            for word in words {
                for end in 1..=word.len() {
                    if !word.is_char_boundary(end) { continue; }
                    let prefix = word[..end].to_string();
                    prefix_index.entry(prefix).or_default().push(id);
                }
            }
        }

        for list in prefix_index.values_mut() {
            list.sort_unstable();
            list.dedup();
        }

        Self { entries, prefix_index }
    }

    pub fn query(&self, input_terms: &[String], max_results: usize) -> Vec<ScoredMatch> {
        if input_terms.is_empty() || self.entries.is_empty() {
            return Vec::new();
        }

        let mut term_sets: Vec<&Vec<usize>> = input_terms.iter()
            .filter_map(|t| self.prefix_index.get(t.as_str()))
            .collect();

        if term_sets.len() < input_terms.len() { return Vec::new(); }

        term_sets.sort_unstable_by_key(|s| s.len());

        let mut candidates: Vec<usize> = term_sets[0].clone();
        for set in &term_sets[1..] {
            candidates = intersect_sorted(&candidates, set);
            if candidates.is_empty() { return Vec::new(); }
        }

        if candidates.len() > MAX_CANDIDATES_TO_SCORE {
            return Vec::new();
        }

        let mut matches: Vec<ScoredMatch> = candidates.iter()
            .filter_map(|&id| score_entry(input_terms, &self.entries[id]))
            .collect();

        matches.sort_unstable_by(|a, b| b.relevance.cmp(&a.relevance));
        matches.truncate(max_results);
        matches
    }

    pub fn entry_count(&self) -> usize { self.entries.len() }
    pub fn index_word_count(&self) -> usize { self.prefix_index.len() }
}

fn intersect_sorted(a: &[usize], b: &[usize]) -> Vec<usize> {
    let mut result = Vec::with_capacity(a.len().min(b.len()));
    let (mut i, mut j) = (0, 0);
    while i < a.len() && j < b.len() {
        match a[i].cmp(&b[j]) {
            std::cmp::Ordering::Equal   => { result.push(a[i]); i += 1; j += 1; }
            std::cmp::Ordering::Less    => i += 1,
            std::cmp::Ordering::Greater => j += 1,
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(url: &str, title: &str) -> HistoryEntry {
        HistoryEntry { url: url.into(), title: title.into(),
                       typed_count: 2, visit_count: 10, days_since_last_visit: 1.0 }
    }

    fn build_test_index() -> InMemoryIndex {
        InMemoryIndex::build(vec![
            e("https://github.com/rust-lang/rust",     "The Rust Programming Language · GitHub"),
            e("https://docs.rs/tokio",                 "tokio - Rust async runtime"),
            e("https://crates.io/crates/serde",        "serde — crates.io"),
            e("https://stackoverflow.com/q/rust-wasm", "Rust WASM — Stack Overflow"),
            e("https://www.mozilla.org/en-US/",        "Mozilla — Home of Firefox"),
        ])
    }

    #[test]
    fn single_term_match() {
        let idx = build_test_index();
        let r = idx.query(&["rust".into()], 8);
        assert!(!r.is_empty());
        assert!(r.iter().all(|m| m.url.to_lowercase().contains("rust") || m.title.to_lowercase().contains("rust")));
    }

    #[test]
    fn multi_term_intersection() {
        let idx = build_test_index();
        let r = idx.query(&["github".into(), "rust".into()], 8);
        assert_eq!(r.len(), 1);
        assert!(r[0].url.contains("rust-lang"));
    }

    #[test]
    fn no_match_returns_empty() {
        let idx = build_test_index();
        let r = idx.query(&["zzznomatch".into()], 8);
        assert!(r.is_empty());
    }

    #[test]
    fn prefix_match_works() {
        let idx = build_test_index();
        let r = idx.query(&["git".into()], 8);
        assert!(!r.is_empty());
        assert!(r.iter().any(|m| m.url.contains("github")));
    }

    #[test]
    fn results_sorted_by_relevance() {
        let idx = build_test_index();
        let r = idx.query(&["rust".into()], 8);
        let relevances: Vec<i32> = r.iter().map(|m| m.relevance).collect();
        let mut sorted = relevances.clone();
        sorted.sort_unstable_by(|a, b| b.cmp(a));
        assert_eq!(relevances, sorted);
    }

    #[test]
    fn max_results_respected() {
        let idx = build_test_index();
        let r = idx.query(&["rust".into()], 2);
        assert!(r.len() <= 2);
    }

    #[test]
    fn empty_terms_returns_empty() {
        let idx = build_test_index();
        assert_eq!(idx.query(&[], 8).len(), 0);
    }

    #[test]
    fn intersect_sorted_correct() {
        assert_eq!(intersect_sorted(&[1,3,5,7], &[3,5,6,7,9]), vec![3,5,7]);
        assert_eq!(intersect_sorted(&[], &[1,2,3]), vec![] as Vec<usize>);
        assert_eq!(intersect_sorted(&[1,2,3], &[]), vec![] as Vec<usize>);
    }
}
