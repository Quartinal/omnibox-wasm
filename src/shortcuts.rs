use serde::{Deserialize, Serialize};
use std::collections::HashMap;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Shortcut {
    pub input_text: String,
    pub destination_url: String,
    pub contents: String,
    pub number_of_hits: u32,
    pub days_since_last_used: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ShortcutMatch {
    pub url: String,
    pub contents: String,
    pub relevance: i32,
    pub match_positions: Vec<(usize, usize)>,
}

const SCORE_MAX: i32 = 1199;
const SCORE_MIN: i32 =  550;

pub struct ShortcutsProvider {
    shortcuts: Vec<Shortcut>,
}

impl ShortcutsProvider {
    pub fn new(shortcuts: Vec<Shortcut>) -> Self {
        Self { shortcuts }
    }

    pub fn get_matches(&self, input: &str, max_results: usize) -> Vec<ShortcutMatch> {
        let input_lower = input.to_lowercase();
        if input_lower.is_empty() { return Vec::new(); }

        let candidates: Vec<&Shortcut> = self.shortcuts.iter()
            .filter(|s| s.input_text.to_lowercase().starts_with(&input_lower))
            .collect();

        if candidates.is_empty() { return Vec::new(); }

        let mut groups: HashMap<String, Vec<&Shortcut>> = HashMap::new();
        for s in candidates {
            let key = strip_url(&s.destination_url);
            groups.entry(key).or_default().push(s);
        }

        let mut matches: Vec<ShortcutMatch> = groups.into_values()
            .map(|group| score_group(&input_lower, group))
            .collect();

        matches.sort_unstable_by(|a, b| b.relevance.cmp(&a.relevance));
        matches.truncate(max_results);
        matches
    }
}

fn score_group(input: &str, group: Vec<&Shortcut>) -> ShortcutMatch {
    let total_hits: u32 = group.iter().map(|s| s.number_of_hits).sum();
    let min_days = group.iter()
        .map(|s| s.days_since_last_used)
        .fold(f64::INFINITY, f64::min);

    let best = group.iter().max_by(|a, b| {
        let fa = typed_fraction(input, &a.input_text);
        let fb = typed_fraction(input, &b.input_text);
        fa.partial_cmp(&fb).unwrap()
    }).unwrap();

    let tf = typed_fraction(input, &best.input_text);
    let relevance = calculate_score(tf, min_days, total_hits);

    let url_lower = best.destination_url.to_lowercase();
    let match_pos = if url_lower.contains(input) {
        let start = url_lower.find(input).unwrap_or(0);
        vec![(start, start + input.len())]
    } else {
        vec![(0, input.len().min(best.destination_url.len()))]
    };

    ShortcutMatch {
        url: best.destination_url.clone(),
        contents: best.contents.clone(),
        relevance,
        match_positions: match_pos,
    }
}

fn typed_fraction(input: &str, shortcut_text: &str) -> f64 {
    if shortcut_text.is_empty() { return 1.0; }
    (input.len() as f64 / shortcut_text.len() as f64).min(1.0)
}

fn calculate_score(typed_fraction: f64, days_ago: f64, hits: u32) -> i32 {
    let recency = (-0.021_f64 * days_ago).exp();

    let hit_factor = ((hits as f64) + 1.0).ln() / 11.0_f64.ln();
    let hit_factor = hit_factor.min(1.0);

    let signal = typed_fraction * 0.55 + recency * 0.30 + hit_factor * 0.15;

    let range = (SCORE_MAX - SCORE_MIN) as f64;
    (SCORE_MIN as f64 + signal * range).round() as i32
}

fn strip_url(url: &str) -> String {
    url.split('#').next().unwrap_or(url)
       .trim_end_matches('/')
       .to_lowercase()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn s(input: &str, url: &str, hits: u32, days: f64) -> Shortcut {
        Shortcut {
            input_text: input.into(),
            destination_url: url.into(),
            contents: format!("{url} — title"),
            number_of_hits: hits,
            days_since_last_used: days,
        }
    }

    #[test]
    fn basic_prefix_match() {
        let p = ShortcutsProvider::new(vec![
            s("github rust", "https://github.com/rust-lang/rust", 5, 1.0),
        ]);
        let r = p.get_matches("git", 8);
        assert_eq!(r.len(), 1);
        assert!(r[0].url.contains("github"));
    }

    #[test]
    fn no_match_returns_empty() {
        let p = ShortcutsProvider::new(vec![s("github", "https://github.com", 1, 1.0)]);
        assert!(p.get_matches("gitlab", 8).is_empty());
    }

    #[test]
    fn higher_typed_fraction_scores_better() {
        let full  = calculate_score(1.0, 1.0, 5);
        let partial = calculate_score(0.33, 1.0, 5);
        assert!(full > partial, "full={full} partial={partial}");
    }

    #[test]
    fn recent_scores_higher() {
        let recent = calculate_score(0.8, 1.0, 5);
        let old    = calculate_score(0.8, 100.0, 5);
        assert!(recent > old, "recent={recent} old={old}");
    }

    #[test]
    fn deduplication_same_url() {
        let p = ShortcutsProvider::new(vec![
            s("wiki", "https://en.wikipedia.org/wiki/Rust",  2, 2.0),
            s("wikipedia rust", "https://en.wikipedia.org/wiki/Rust", 5, 1.0),
        ]);
        let r = p.get_matches("wi", 8);
        assert_eq!(r.len(), 1);
    }

    #[test]
    fn score_in_range() {
        for &tf in &[0.0_f64, 0.25, 0.5, 0.75, 1.0] {
            let s = calculate_score(tf, 5.0, 3);
            assert!(s >= SCORE_MIN && s <= SCORE_MAX,
                    "score {s} out of range for tf={tf}");
        }
    }
}
