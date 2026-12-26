//! 使用变量's help: the variables a text can name, what it types now and what of it is not filled in (Android's
//! TextVariableHelp).

use crate::panics::calm;
use std::sync::{Mutex, MutexGuard, PoisonError};
use youmo_board::key_slots::now_of;
use youmo_board::popup_editor;
use youmo_engine::phrase::{Phrase, TextVariables};

/// `written` as put in a text (`${year}`), `now` what it types.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TextVariable {
    pub written: String,
    pub now: String,
}

/// Every variable at [clock] (yyyyMMddHHmmss, local), in `TextVariables::VARIABLES`' order.
#[uniffi::export]
pub fn text_variables(clock: i64) -> Vec<TextVariable> {
    calm(Vec::new, || {
        let now = now_of(clock);
        let row = |name: &&str| {
            let written = format!("${{{name}}}");
            TextVariable { now: TextVariables::expand(&written, &now), written }
        };
        TextVariables::VARIABLES.iter().map(row).collect()
    })
}

/// A part not filled in: `dropped` a name not known, else typed as written.
#[derive(Clone, Debug, PartialEq, uniffi::Record)]
pub struct TextVariableProblem {
    pub written: String,
    pub dropped: bool,
}

#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct TextFilledIn {
    pub now: String,
    pub problems: Vec<TextVariableProblem>,
}

/// [text] at [clock]; [item]: a long press's, read as it is stored (one line, trimmed).
#[uniffi::export]
pub fn text_filled_in(text: String, clock: i64, item: bool) -> TextFilledIn {
    calm(TextFilledIn::default, || {
        let template = if item { popup_editor::template(&text) } else { text };
        let problems = TextVariables::problems(&template).into_iter();
        TextFilledIn {
            now: TextVariables::expand(&template, &now_of(clock)),
            problems: problems.map(|p| TextVariableProblem { written: p.written, dropped: p.dropped }).collect(),
        }
    })
}

/// [template] at [clock], as it is typed.
#[uniffi::export]
pub fn fill_in(template: String, clock: i64) -> String {
    calm(String::new, || TextVariables::expand(&template, &youmo_board::key_slots::now_of(clock)))
}

/// A custom phrase's value as its editor shows it: 使用变量 ticked or not.
#[derive(Clone, Debug, Default, PartialEq, uniffi::Record)]
pub struct PhraseForm {
    pub text: String,
    pub ticked: bool,
}

#[uniffi::export]
pub fn phrase_form(value: String) -> PhraseForm {
    calm(PhraseForm::default, || {
        let (text, ticked) = Phrase::form_of(&value);
        PhraseForm { text, ticked }
    })
}

/// What it is stored as again.
#[uniffi::export]
pub fn phrase_value(text: String, ticked: bool) -> String {
    calm(|| text.clone(), || Phrase::value_of(&text, ticked))
}

/// What is on screen filled in from variables, to redraw as it changes ([youmo_board::live_texts::LiveTexts]): `clock`
/// yyyyMMddHHmmss, `ms` since the epoch.
#[derive(uniffi::Object, Default)]
pub struct LiveTexts {
    texts: Mutex<youmo_board::live_texts::LiveTexts>,
}

#[uniffi::export]
impl LiveTexts {
    #[uniffi::constructor]
    pub fn new() -> Self {
        calm(Self::default, Self::default)
    }

    pub fn show(&self, by: String, templates: Vec<String>, clock: i64) {
        calm(|| (), || self.locked().show(&by, templates, clock));
    }

    pub fn seen(&self, seen: bool) {
        calm(|| (), || self.locked().seen(seen));
    }

    /// Those to draw again.
    pub fn turn(&self, clock: i64) -> Vec<String> {
        calm(Vec::new, || self.locked().turn(clock))
    }

    /// None: no timer.
    pub fn wait(&self, ms: i64) -> Option<i64> {
        calm(|| None, || self.locked().wait(ms))
    }
}

impl LiveTexts {
    fn locked(&self) -> MutexGuard<'_, youmo_board::live_texts::LiveTexts> {
        self.texts.lock().unwrap_or_else(PoisonError::into_inner)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // @Uat("ST-125")
    #[test]
    fn a_text_is_filled_in_and_its_mistakes_told() {
        let at = 20_261_225_134_502;
        let rows = text_variables(at);
        assert_eq!((rows.len(), rows[0].written.as_str(), rows[0].now.as_str()), (26, "${year}", "2026"));
        let f = text_filled_in(" $year年\n$yaer$5".into(), at, true);
        assert_eq!(f.now, "2026年 $5");
        let told: Vec<_> = f.problems.iter().map(|p| (p.written.as_str(), p.dropped)).collect();
        assert_eq!(told, [("$yaer", true), ("$5", false)]);
        assert_eq!(text_filled_in(" $day".into(), at, false).now, " 25");
    }
}
