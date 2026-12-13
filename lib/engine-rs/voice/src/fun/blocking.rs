// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! A Fun-ASR block's text as typing would write it (`FunBlocking`): held-back characters first, then the user's
//! blocked words, each written another way the language's alike gives or the block recognized again.

use crate::blocking::{self, Fix};
use crate::choice::Language;
use crate::jtext::Text;
use std::collections::{HashMap, HashSet, VecDeque};

const UNHELD_KEPT: usize = 64;

#[derive(Clone, Debug, Default)]
pub struct FunBlocking {
    blocked: Vec<Text>,
    held: HashSet<Text>,
    // every shown text is fixed again as it grows: the same word asked once a talk
    asked: HashMap<Text, Vec<Text>>,
    // an answer timed out is empty too: kept only once said twice, so one slow answer does not hold for the talk
    empty_once: HashSet<Text>,
    // the same text is fixed again (a tick's, then its part's end): its held characters' scores not asked again;
    // the least lately used first
    unheld_of: VecDeque<(Text, Text)>,
}

// the language with its alike asked once a talk
struct Asking<'a> {
    language: &'a mut dyn Language,
    asked: &'a mut HashMap<Text, Vec<Text>>,
    empty_once: &'a mut HashSet<Text>,
}

impl Language for Asking<'_> {
    fn boundaries(&mut self, texts: &[Text]) -> HashMap<Text, Vec<i32>> {
        self.language.boundaries(texts)
    }

    fn log_probs(&mut self, texts: &[Text]) -> Option<Vec<f32>> {
        self.language.log_probs(texts)
    }

    fn alike(&mut self, text: &[u16]) -> Vec<Text> {
        if let Some(a) = self.asked.get(text) {
            return a.clone();
        }
        let a = self.language.alike(text);
        if !a.is_empty() || !self.empty_once.insert(text.to_vec()) {
            self.asked.insert(text.to_vec(), a.clone());
        }
        a
    }
}

impl FunBlocking {
    pub fn new(blocked: Vec<Text>, held: HashSet<Text>) -> Self {
        FunBlocking { blocked, held, ..Default::default() }
    }

    pub fn fix(&mut self, text: &[u16], language: &mut dyn Language) -> Fix {
        let mut asking = Asking { language, asked: &mut self.asked, empty_once: &mut self.empty_once };
        let unheld = match self.unheld_of.iter().position(|(k, _)| k == text) {
            Some(i) => {
                let e = self.unheld_of.remove(i).expect("found");
                let v = e.1.clone();
                self.unheld_of.push_back(e);
                v
            }
            None => {
                let v = blocking::unheld(text, &self.held, &mut asking);
                self.unheld_of.push_back((text.to_vec(), v.clone()));
                if self.unheld_of.len() > UNHELD_KEPT {
                    self.unheld_of.pop_front();
                }
                v
            }
        };
        blocking::fix(&unheld, &self.blocked, &mut asking)
    }
}
