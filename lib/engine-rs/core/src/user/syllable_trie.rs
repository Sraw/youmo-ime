// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

const ROOT: i32 = 0;

/// The words the user model made, by syllables (`SyllableTrie`): node 0 the root, children sorted by syllable, a
/// node's words in the order they came.
#[derive(Clone, Debug)]
pub struct SyllableTrie {
    child_syllables: Vec<Vec<i32>>,
    child_nodes: Vec<Vec<i32>>,
    node_words: Vec<Vec<i32>>,
}

impl Default for SyllableTrie {
    fn default() -> Self {
        SyllableTrie { child_syllables: vec![Vec::new()], child_nodes: vec![Vec::new()], node_words: vec![Vec::new()] }
    }
}

impl SyllableTrie {
    pub fn child(&self, node: i32, syllable: i32) -> i32 {
        match self.child_syllables[node as usize].binary_search(&syllable) {
            Ok(at) => self.child_nodes[node as usize][at],
            Err(_) => -1,
        }
    }

    pub fn child_count(&self, node: i32) -> i32 {
        self.child_syllables[node as usize].len() as i32
    }

    pub fn word_count(&self, node: i32) -> i32 {
        self.node_words[node as usize].len() as i32
    }

    pub fn word(&self, node: i32, index: i32) -> i32 {
        self.node_words[node as usize][index as usize]
    }

    pub fn add(&mut self, syllables: &[i32], word: i32) {
        let mut node = ROOT;
        for &s in syllables {
            let mut next = self.child(node, s);
            if next < 0 {
                next = self.node_words.len() as i32;
                self.child_syllables.push(Vec::new());
                self.child_nodes.push(Vec::new());
                self.node_words.push(Vec::new());
                let at = self.child_syllables[node as usize].binary_search(&s).unwrap_err();
                self.child_syllables[node as usize].insert(at, s);
                self.child_nodes[node as usize].insert(at, next);
            }
            node = next;
        }
        self.node_words[node as usize].push(word);
    }

    /// The nodes stay: a walk down them finds no word, and the next start leaves them out.
    pub fn remove(&mut self, syllables: &[i32], word: i32) {
        let mut node = ROOT;
        for &s in syllables {
            node = self.child(node, s);
            if node < 0 {
                return;
            }
        }
        self.node_words[node as usize].retain(|&w| w != word);
    }
}
