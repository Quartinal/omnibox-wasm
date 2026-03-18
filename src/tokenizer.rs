#[derive(Debug, Clone, PartialEq)]
pub struct Word {
    pub text: String,
    pub start: usize,
    pub is_word_start: bool,
}

fn is_separator(c: char) -> bool {
    matches!(c, '/' | '.' | '-' | '_' | ':' | '?' | '=' | '&' | '#' | '+'
              | ' ' | '\t' | '\n' | ',' | ';' | '!' | '@' | '%')
}

pub fn tokenize(text: &str) -> Vec<Word> {
    let lower = text.to_lowercase();
    let mut words = Vec::new();
    let mut word_start: Option<usize> = None;

    for (i, c) in lower.char_indices() {
        if is_separator(c) {
            if let Some(start) = word_start.take() {
                let w = lower[start..i].to_string();
                if !w.is_empty() {
                    words.push(Word { text: w, start, is_word_start: true });
                }
            }
        } else if word_start.is_none() {
            word_start = Some(i);
        }
    }
    if let Some(start) = word_start {
        let w = lower[start..].to_string();
        if !w.is_empty() {
            words.push(Word { text: w, start, is_word_start: true });
        }
    }
    words
}

pub fn tokenize_title(title: &str) -> Vec<Word> {
    let base = tokenize(title);
    let mut result = Vec::new();
    for word in base {
        result.push(word.clone());
        let chars: Vec<char> = word.text.chars().collect();
        let mut sub_start = 0usize;
        for i in 1..chars.len() {
            let prev = chars[i - 1];
            let curr = chars[i];
            let boundary = (prev.is_alphabetic() && curr.is_numeric())
                || (prev.is_numeric() && curr.is_alphabetic())
                || (prev.is_lowercase() && curr.is_uppercase());
            if boundary {
                let sub = word.text[sub_start..].chars().take(i - sub_start).collect::<String>();
                if sub.len() > 1 {
                    result.push(Word { text: sub, start: word.start + sub_start, is_word_start: sub_start == 0 });
                }
                sub_start = i;
            }
        }
    }
    result
}

pub fn token_texts(text: &str) -> Vec<String> {
    tokenize(text).into_iter().map(|w| w.text).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn url_tokens() {
        let tokens = token_texts("https://github.com/rust-lang/rust");
        assert!(tokens.contains(&"github".to_string()));
        assert!(tokens.contains(&"com".to_string()));
        assert!(tokens.contains(&"rust".to_string()));
        assert!(tokens.contains(&"lang".to_string()));
    }

    #[test]
    fn multi_term() {
        let tokens = token_texts("google.com/search?q=rust+wasm");
        assert!(tokens.contains(&"google".to_string()));
        assert!(tokens.contains(&"search".to_string()));
        assert!(tokens.contains(&"rust".to_string()));
        assert!(tokens.contains(&"wasm".to_string()));
    }

    #[test]
    fn empty() {
        assert_eq!(token_texts(""), vec![] as Vec<String>);
    }

    #[test]
    fn title_tokens() {
        let tokens: Vec<String> = tokenize_title("GitHub - The Home of Open Source")
            .into_iter().map(|w| w.text).collect();
        assert!(tokens.contains(&"github".to_string()));
        assert!(tokens.contains(&"home".to_string()));
        assert!(tokens.contains(&"open".to_string()));
        assert!(tokens.contains(&"source".to_string()));
    }
}
