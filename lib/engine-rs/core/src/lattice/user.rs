// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// The user's words beside the shipped dictionary (`UserWords`): a syllable trie like the dictionary's, with ids
/// from the vocabulary's size up so they share the decoder's id space. Text is UTF-16, as the Kotlin engine's.
pub trait UserWords {
    fn root(&self) -> i32 {
        0
    }

    /// The child of [node] reached by [syllable], or -1.
    fn child(&self, node: i32, syllable: i32) -> i32;

    fn child_count(&self, node: i32) -> i32;

    fn word_count(&self, node: i32) -> i32;

    fn word(&self, node: i32, index: i32) -> i32;

    /// Of this trie's words.
    fn text(&self, word: i32) -> Vec<u16>;

    /// Whether [word] is blocked as read at [node]: the dictionary's node for a dictionary word, -1 for one of
    /// this trie's.
    fn blocked(&self, _word: i32, _node: i32) -> bool {
        false
    }

    /// Offered only as the word the input starts with, never mid-sentence: imported-only.
    fn start_only(&self, _word: i32) -> bool {
        false
    }

    /// Imported-only words by syllables, walked from the input's start only.
    fn start_words(&self) -> Option<&dyn StartWords> {
        None
    }

    /// The user's merged dictionaries by syllables, words best first: walked beside this trie everywhere.
    fn merged_words(&self) -> Option<&dyn StartWords> {
        None
    }

    fn is_merged(&self, _word: i32) -> bool {
        false
    }

    /// Unique to this one in the process, to key what is cached of it; None: nothing kept.
    fn serial(&self) -> Option<i64> {
        None
    }

    fn for_each_merged_of_text(&self, _text: &[u16], _visit: &mut dyn FnMut(i32)) {}

    /// Any merged word is the user's choice: a walker cutting a node's words at a limit looks past it.
    fn any_merged_chosen(&self) -> bool {
        false
    }

    fn any_merged_counted(&self) -> bool {
        true
    }

    /// Owned or added by hand.
    fn chosen(&self, _word: i32) -> bool {
        false
    }

    fn blocked_anyhow(&self, _word: i32) -> bool {
        false
    }

    /// Whether [text] is blocked in any reading, for one whose id the asker does not have.
    fn blocks_text(&self, _text: &[u16]) -> bool {
        false
    }

    /// [word]'s syllables as the user typed it while still their choice (typed or added); None if never,
    /// imported-only, or forgotten.
    fn reading(&self, _word: i32) -> Option<Vec<i32>> {
        None
    }

    /// 0 for never typed.
    fn count(&self, _word: i32) -> f32 {
        0.0
    }

    /// Whether the user typed [text] as a word, whichever reading or id it has.
    fn typed_text(&self, _text: &[u16]) -> bool {
        false
    }

    /// Typed or chosen: the only words read through a lone 双拼 key mid-input.
    fn typed(&self, word: i32) -> bool {
        self.count(word) > 0.0 || self.chosen(word)
    }

    /// False only where no typed word is at or below dictionary [node].
    fn typed_below(&self, _node: i32) -> bool {
        true
    }

    /// The first node from [from] on that is [typed_below](Self::typed_below); past the last (or -1) for none.
    fn next_typed_below(&self, from: i32) -> i32 {
        from
    }

    fn merged_typed_below(&self, _node: i32) -> bool {
        true
    }

    /// The model word [word] is as context and when scored.
    fn model_word(&self, word: i32) -> i32 {
        word
    }
}

/// A syllable trie beside the user's (`StartWords`): imported-only words, or merged dictionaries.
pub trait StartWords {
    fn root(&self) -> i32 {
        0
    }

    fn child(&self, node: i32, syllable: i32) -> i32;

    fn first_child(&self, node: i32) -> i32;

    fn child_count(&self, node: i32) -> i32;

    fn syllable(&self, node: i32) -> i32;

    fn word_count(&self, node: i32) -> i32;

    fn word(&self, node: i32, index: i32) -> i32;
}
