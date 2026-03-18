use std::collections::HashSet;

#[derive(Debug, Clone, PartialEq)]
pub enum InputType {
    Url,
    Query,
    Unknown,
}

#[derive(Debug, Clone)]
pub struct AutocompleteInput {
    pub text: String,
    pub input_type: InputType,
    pub canonicalized: String,
}

impl AutocompleteInput {
    pub fn parse(raw: &str) -> Self {
        let text = raw.trim().to_string();
        let (input_type, canonicalized) = classify(&text);
        Self { text, input_type, canonicalized }
    }
}

const URL_SCHEMES: &[&str] = &[
    "http://", "https://", "ftp://", "file://",
    "data:", "javascript:", "about:", "chrome://",
    "chrome-extension://", "view-source:",
];

fn known_tlds() -> HashSet<&'static str> {
    [
        "com","org","net","edu","gov","io","co","app","dev","ai","uk","us",
        "ca","de","fr","au","jp","ru","cn","in","br","mx","it","es","nl",
        "se","no","fi","dk","pl","ch","at","be","nz","za","sg","hk","tw",
        "kr","info","biz","name","pro","mobi","tv","me","ly","fm","to",
        "sh","ac","gg","xyz","online","site","tech","store","shop","blog",
        "news","media","agency","local",
    ].into_iter().collect()
}

fn classify(text: &str) -> (InputType, String) {
    if text.is_empty() { return (InputType::Query, String::new()); }
    let lower = text.to_lowercase();

    for &scheme in URL_SCHEMES {
        if lower.starts_with(scheme) {
            return (InputType::Url, strip_scheme_and_slash(&lower, scheme));
        }
    }

    if lower.starts_with("www.") {
        return (InputType::Url, strip_trailing_slash(&lower));
    }

    if text.contains(' ') {
        return (InputType::Query, lower);
    }

    if has_port(&lower) {
        return (InputType::Url, lower);
    }

    if looks_like_ip(&lower) {
        return (InputType::Url, lower);
    }

    if let Some(slash) = lower.find('/') {
        if lower[..slash].contains('.') {
            return (InputType::Url, strip_trailing_slash(&lower));
        }
    }

    if let Some(tld) = extract_tld(&lower) {
        if known_tlds().contains(tld.as_str()) {
            return (InputType::Url, strip_trailing_slash(&lower));
        }
    }

    if !lower.contains('.') && !lower.contains('@') {
        return (InputType::Unknown, lower);
    }

    (InputType::Query, lower)
}

fn strip_scheme_and_slash(s: &str, scheme: &str) -> String {
    strip_trailing_slash(&s[scheme.len()..])
}

fn strip_trailing_slash(s: &str) -> String {
    s.trim_end_matches('/').to_string()
}

fn extract_tld(host: &str) -> Option<String> {
    let host = host.split('/').next().unwrap_or(host);
    host.rfind('.').map(|i| host[i + 1..].to_lowercase())
}

fn has_port(s: &str) -> bool {
    if let Some(colon) = s.rfind(':') {
        let after = &s[colon + 1..];
        let before = &s[..colon];
        return !before.contains('/') && !after.is_empty() && after.chars().all(|c| c.is_ascii_digit());
    }
    false
}

fn looks_like_ip(s: &str) -> bool {
    let parts: Vec<&str> = s.split('.').collect();
    if parts.len() == 4 { return parts.iter().all(|p| p.parse::<u8>().is_ok()); }
    s.matches(':').count() >= 2
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test] fn explicit_https() { assert_eq!(AutocompleteInput::parse("https://github.com/rust").input_type, InputType::Url); }
    #[test] fn www_prefix() { assert_eq!(AutocompleteInput::parse("www.example.com").input_type, InputType::Url); }
    #[test] fn tld() { assert_eq!(AutocompleteInput::parse("github.com").input_type, InputType::Url); }
    #[test] fn query_spaces() { assert_eq!(AutocompleteInput::parse("how to use rust").input_type, InputType::Query); }
    #[test] fn single_word() { assert_eq!(AutocompleteInput::parse("rust").input_type, InputType::Unknown); }
    #[test] fn ip() { assert_eq!(AutocompleteInput::parse("192.168.1.1").input_type, InputType::Url); }
    #[test] fn port() { assert_eq!(AutocompleteInput::parse("localhost:3000").input_type, InputType::Url); }
    #[test] fn canonical_strips_scheme() { assert_eq!(AutocompleteInput::parse("https://github.com/").canonicalized, "github.com"); }
}
