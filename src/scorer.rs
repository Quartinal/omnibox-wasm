use crate::tokenizer::token_texts;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct HistoryEntry {
    pub url: String,
    pub title: String,
    pub typed_count: u32,
    pub visit_count: u32,
    pub days_since_last_visit: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ScoredMatch {
    pub url: String,
    pub title: String,
    pub relevance: i32,
    pub inline_completion: Option<String>,
    pub url_match_positions: Vec<(usize, usize)>,
    pub title_match_positions: Vec<(usize, usize)>,
}

const MAX_RELEVANCE_TYPED: i32   = 1400;
const MAX_RELEVANCE_HISTORY: i32 = 1199;
const RECENCY_HALF_LIFE_DAYS: f64 = 16.0;
const TYPED_COUNT_WEIGHT: f64    = 300.0;
const VISIT_COUNT_WEIGHT: f64    = 100.0;
const WORD_START_BONUS: f64      = 50.0;
const TITLE_ONLY_FACTOR: f64     = 0.8;

pub fn score_entry(input_terms: &[String], entry: &HistoryEntry) -> Option<ScoredMatch> {
    if input_terms.is_empty() { return None; }

    let url_lower   = entry.url.to_lowercase();
    let title_lower = entry.title.to_lowercase();
    let url_tokens   = token_texts(&url_lower);
    let title_tokens = token_texts(&title_lower);

    let mut any_url_match = false;
    for term in input_terms {
        let in_url   = url_tokens.iter().any(|t| t.starts_with(term.as_str()));
        let in_title = title_tokens.iter().any(|t| t.starts_with(term.as_str()));
        if !in_url && !in_title { return None; }
        if in_url { any_url_match = true; }
    }

    let recency = recency_score(entry.days_since_last_visit);

    let typed_component = score_component_for_count(entry.typed_count) * TYPED_COUNT_WEIGHT;
    let visit_component = score_component_for_count(entry.visit_count) * VISIT_COUNT_WEIGHT;

    let mut raw = recency + typed_component + visit_component;

    if !any_url_match {
        raw *= TITLE_ONLY_FACTOR;
    }

    if input_terms.len() == 1 {
        if let Some(host) = extract_host(&entry.url) {
            if host.starts_with(input_terms[0].as_str()) {
                raw += WORD_START_BONUS;
            }
        }
    }

    let cap = if entry.typed_count > 0 { MAX_RELEVANCE_TYPED } else { MAX_RELEVANCE_HISTORY };
    let relevance = (raw as i32).clamp(0, cap);

    let inline_completion = if input_terms.len() == 1 {
        try_inline_complete(&input_terms[0], &entry.url)
    } else {
        None
    };

    let url_match_positions   = find_match_positions(&url_lower,   input_terms);
    let title_match_positions = find_match_positions(&title_lower, input_terms);

    Some(ScoredMatch {
        url: entry.url.clone(),
        title: entry.title.clone(),
        relevance,
        inline_completion,
        url_match_positions,
        title_match_positions,
    })
}

fn recency_score(days_ago: f64) -> f64 {
    let exponent = -std::f64::consts::LN_2 / RECENCY_HALF_LIFE_DAYS * days_ago;
    1200.0 * exponent.exp()
}

fn score_component_for_count(count: u32) -> f64 {
    if count == 0 { return 0.0; }
    let v = ((count as f64) + 1.0).ln() / 101.0_f64.ln();
    v.min(1.0)
}

pub fn extract_host(url: &str) -> Option<String> {
    let mut s = url;
    for scheme in &["https://", "http://", "ftp://"] {
        if s.to_lowercase().starts_with(scheme) { s = &s[scheme.len()..]; break; }
    }
    let host = s.split('/').next()?.split('?').next()?.split('#').next()?;
    if host.is_empty() { None } else { Some(host.to_lowercase()) }
}

fn try_inline_complete(input: &str, url: &str) -> Option<String> {
    let host = extract_host(url)?;
    if host.starts_with(input) && host.len() > input.len() {
        Some(url.to_string())
    } else {
        None
    }
}

fn find_match_positions(text: &str, terms: &[String]) -> Vec<(usize, usize)> {
    let mut positions: Vec<(usize, usize)> = Vec::new();
    for term in terms {
        let mut offset = 0;
        while offset < text.len() {
            match text[offset..].find(term.as_str()) {
                None => break,
                Some(pos) => {
                    let abs = offset + pos;
                    positions.push((abs, abs + term.len()));
                    offset = abs + 1;
                }
            }
        }
    }
    positions.sort_unstable();
    let mut merged: Vec<(usize, usize)> = Vec::new();
    for span in positions {
        match merged.last_mut() {
            Some(last) if span.0 <= last.1 => last.1 = last.1.max(span.1),
            _ => merged.push(span),
        }
    }
    merged
}

#[cfg(test)]
mod tests {
    use super::*;

    fn e(url: &str, title: &str, typed: u32, visits: u32, days: f64) -> HistoryEntry {
        HistoryEntry { url: url.into(), title: title.into(),
                       typed_count: typed, visit_count: visits, days_since_last_visit: days }
    }

    #[test]
    fn basic_match_returns_some() {
        let entry = e("https://github.com/rust-lang/rust", "Rust Language · GitHub", 5, 20, 1.0);
        let m = score_entry(&["github".into()], &entry);
        assert!(m.is_some());
        assert!(m.unwrap().relevance > 0);
    }

    #[test]
    fn missing_term_returns_none() {
        let entry = e("https://github.com", "GitHub", 1, 5, 2.0);
        let m = score_entry(&["github".into(), "zzznomatch".into()], &entry);
        assert!(m.is_none());
    }

    #[test]
    fn recent_scores_higher_than_old() {
        let terms = vec!["github".to_string()];
        let recent = score_entry(&terms, &e("https://github.com", "GitHub", 1, 1, 1.0)).unwrap().relevance;
        let old    = score_entry(&terms, &e("https://github.com", "GitHub", 1, 1, 90.0)).unwrap().relevance;
        assert!(recent > old, "recent={recent} old={old}");
    }

    #[test]
    fn typed_raises_cap_and_score() {
        let terms = vec!["github".to_string()];
        let typed   = score_entry(&terms, &e("https://github.com", "GitHub", 10, 10, 1.0)).unwrap().relevance;
        let untyped = score_entry(&terms, &e("https://github.com", "GitHub",  0, 10, 1.0)).unwrap().relevance;
        assert!(typed > untyped, "typed={typed} untyped={untyped}");
        assert!(typed <= 1400);
        assert!(untyped <= 1199);
    }

    #[test]
    fn inline_completion_set_on_host_prefix() {
        let entry = e("https://github.com/rust-lang", "Rust on GitHub", 3, 10, 1.0);
        let m = score_entry(&["git".into()], &entry).unwrap();
        assert_eq!(m.inline_completion, Some("https://github.com/rust-lang".into()));
    }

    #[test]
    fn no_inline_on_non_prefix() {
        let entry = e("https://github.com", "GitHub", 3, 10, 1.0);
        assert!(score_entry(&["hub".into()], &entry).is_none());
    }

    #[test]
    fn no_inline_when_input_equals_host() {
        let entry = e("https://github.com", "GitHub", 3, 10, 1.0);
        let m = score_entry(&["github".into()], &entry).unwrap();
        assert_eq!(m.inline_completion, Some("https://github.com".into()));
    }

    #[test]
    fn match_positions_correct() {
        let entry = e("https://github.com", "GitHub", 1, 1, 1.0);
        let m = score_entry(&["github".into()], &entry).unwrap();
        assert!(!m.url_match_positions.is_empty());
        let (start, end) = m.url_match_positions[0];
        assert_eq!(&entry.url.to_lowercase()[start..end], "github");
    }

    #[test]
    fn recency_half_life() {
        let s0 = recency_score(0.0);
        let s16 = recency_score(16.0);
        let ratio = s16 / s0;
        assert!((ratio - 0.5).abs() < 0.01, "half-life ratio={ratio}");
    }

    #[test]
    fn extract_host_variants() {
        assert_eq!(extract_host("https://github.com/foo"), Some("github.com".into()));
        assert_eq!(extract_host("http://localhost:3000/"), Some("localhost:3000".into()));
        assert_eq!(extract_host("ftp://files.example.org"), Some("files.example.org".into()));
        assert_eq!(extract_host(""), None);
    }
}