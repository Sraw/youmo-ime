//! Kotlin `MarkContent` (Env.kt): what a key's swipe mark shows.
use crate::icons::SHORT_TEXT;

#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum MarkContent {
    Icon(String),
    /// shorter: drawn where text has no room; shortest where that has none either; then sign. named: a name, squeezed
    /// only so far.
    Text {
        text: String,
        shorter: Option<String>,
        shortest: Option<String>,
        sign: String,
        named: bool,
    },
    Symbol(String),
    Empty,
}

impl MarkContent {
    /// Kotlin `Text(text, shorter, sign = SIGN, named = sign != SIGN)`.
    pub fn text(text: impl Into<String>, shorter: Option<String>, sign: Option<String>) -> MarkContent {
        let sign = sign.unwrap_or_else(|| SHORT_TEXT.to_string());
        let named = sign != SHORT_TEXT;
        MarkContent::Text { text: text.into(), shorter, shortest: None, sign, named }
    }

    pub fn is_symbol(&self) -> bool {
        matches!(self, MarkContent::Symbol(_))
    }

    /// Kotlin `Text.ladder`.
    pub fn ladder(&self) -> Vec<MarkContent> {
        let MarkContent::Text { shorter, shortest, sign, named, .. } = self else { return Vec::new() };
        let mut out = Vec::new();
        for s in [shorter, shortest].into_iter().flatten() {
            out.push(MarkContent::Text {
                text: s.clone(),
                shorter: None,
                shortest: None,
                sign: sign.clone(),
                named: *named,
            });
        }
        out.push(MarkContent::Icon(sign.clone()));
        out
    }
}
