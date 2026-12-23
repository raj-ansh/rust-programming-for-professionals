//! Text analysis in plain Rust (usable natively and from Wasm).

use std::collections::HashMap;

const WORDS_PER_MINUTE: u32 = 200;
const STOP_WORDS: [&str; 10] =
    ["a", "an", "and", "the", "of", "to", "in", "is", "it", "for"];

#[derive(Debug, Clone, PartialEq)]
pub struct Stats {
    pub words: u32,
    pub sentences: u32,
    pub reading_seconds: u32,
    pub top_words: Vec<String>,
}

/// Counts words, sentences, reading time and the three most frequent
/// non-stop-words (ties broken alphabetically).
pub fn analyze(text: &str) -> Stats {
    let mut counts: HashMap<String, u32> = HashMap::new();
    let mut words = 0_u32;

    for token in text.split_whitespace() {
        let word = token
            .trim_matches(|c: char| !c.is_alphanumeric())
            .to_lowercase();
        if word.is_empty() {
            continue; // a lone dash or punctuation mark
        }
        words += 1;
        if !STOP_WORDS.contains(&word.as_str()) {
            *counts.entry(word).or_insert(0) += 1;
        }
    }

    let mut ranked: Vec<(String, u32)> = counts.into_iter().collect();
    ranked.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    let top_words = ranked.into_iter().take(3).map(|(w, _)| w).collect();

    Stats {
        words,
        sentences: count_sentences(text),
        reading_seconds: (words * 60).div_ceil(WORDS_PER_MINUTE),
        top_words,
    }
}

/// A sentence ends at `.`, `!` or `?` followed by whitespace or the end
/// of the text, so "..." counts once and "3.5" does not count.
fn count_sentences(text: &str) -> u32 {
    let mut chars = text.chars().peekable();
    let mut sentences = 0;
    while let Some(c) = chars.next() {
        let at_boundary = chars.peek().is_none_or(|next| next.is_whitespace());
        if matches!(c, '.' | '!' | '?') && at_boundary {
            sentences += 1;
        }
    }
    sentences
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn analyzes_a_short_text() {
        let s = analyze("Rust is fast. Rust is safe! Is Rust fun?");
        assert_eq!(s.words, 9);
        assert_eq!(s.sentences, 3);
        assert_eq!(s.reading_seconds, 3); // 9 words at 200 wpm = 2.7 s
        assert_eq!(s.top_words, ["rust", "fast", "fun"]);
    }

    #[test]
    fn handles_ellipses_decimals_and_empty_text() {
        assert_eq!(count_sentences("Wait... what? It costs 3.5 dollars."), 3);
        let empty = analyze("   ");
        assert_eq!(empty.words, 0);
        assert_eq!(empty.sentences, 0);
        assert!(empty.top_words.is_empty());
    }

    #[test]
    fn ignores_punctuation_only_tokens_and_case() {
        let s = analyze("Mug - MUG, mug! Lamp.");
        assert_eq!(s.words, 4);
        assert_eq!(s.top_words, ["mug", "lamp"]);
    }
}
