//! JavaScript bindings for `stats`.

mod stats;

pub use stats::{Stats, analyze};
use wasm_bindgen::prelude::*;

/// The analysis result, as a JavaScript class.
#[wasm_bindgen]
pub struct TextReport {
    inner: Stats,
}

#[wasm_bindgen]
impl TextReport {
    #[wasm_bindgen(getter)]
    pub fn words(&self) -> u32 {
        self.inner.words
    }

    #[wasm_bindgen(getter)]
    pub fn sentences(&self) -> u32 {
        self.inner.sentences
    }

    #[wasm_bindgen(getter = readingSeconds)]
    pub fn reading_seconds(&self) -> u32 {
        self.inner.reading_seconds
    }

    #[wasm_bindgen(js_name = topWords)]
    pub fn top_words(&self) -> Vec<String> {
        self.inner.top_words.clone()
    }
}

/// Analyzes `text`. Exposed to JavaScript as `analyzeText(text)`.
#[wasm_bindgen(js_name = analyzeText)]
pub fn analyze_text(text: &str) -> TextReport {
    TextReport {
        inner: analyze(text),
    }
}
