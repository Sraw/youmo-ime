//! English's word changed whole at nearly every press of its nine keys, sooner than a slow field confirms the last one
//! (a page busy at each input, or any page: ArkWeb answers a read some 100 ms late, measured): nothing unconfirmed is deleted, so the field keeps the word it has till it confirms that,
//! and what is typed meanwhile is owed to it.
use super::{Editing, READ_LATE_MS, Read};

/// What is to stand where the field has [Editing::word].
#[derive(Clone, Debug, Default)]
pub struct Owed {
    /// Committed since.
    done: String,
    word: String,
}

impl Editing {
    /// ArkTS is to ask [step](Self::step) again, though the field tells nothing more.
    pub fn owes(&self) -> bool {
        self.owed.is_some()
    }

    // a reply while something is owed: written now if the field has the word, owed too if it may still confirm it
    pub(super) fn owe_more(&mut self, owed: Owed, commit: &str, delete: i32, word: &str, read: Read) {
        // the engine's space, taken back
        let stays = owed.done.chars().count() as i32 - delete;
        let done: String = owed.done.chars().take(stays.max(0) as usize).chain(commit.chars()).collect();
        self.owed = Some(Owed { done, word: word.into() });
        if stays < 0 || !self.pay(read) && !self.waits() {
            self.pay_unsure();
        }
    }

    /// Whether the field may still confirm what it was given: what it told already, a read may be from before.
    pub(super) fn waits(&mut self) -> bool {
        !self.unheard && (!self.settled() || (self.session.clock)() - self.since <= READ_LATE_MS)
    }

    pub(super) fn owe(&mut self, commit: &str, word: &str) {
        self.owed = Some(Owed { done: commit.into(), word: word.into() });
    }

    // true where nothing is owed any more
    pub(super) fn pay(&mut self, read: Read) -> bool {
        let Some(owed) = self.owed.take() else { return true };
        let text = format!("{}{}", owed.done, owed.word);
        let (kept, gone) = self.change(&text, 0);
        if gone > 0 {
            let Some(before) = self.known(gone, read).filter(|b| self.ends(b, &self.word, gone)) else {
                self.owed = Some(owed);
                return false;
            };
            self.delete(gone, &before);
        }
        self.insert(&text.chars().skip(kept).collect::<String>());
        self.word = owed.word;
        true
    }

    // never confirmed: the word there stays, a letter for each key after it
    pub(super) fn pay_unsure(&mut self) {
        if let Some(owed) = self.owed.take() {
            let rest = owed.done.chars().chain(owed.word.chars()).skip(self.word.chars().count());
            self.insert(&rest.collect::<String>());
            self.word.clear();
            self.let_go = true;
        }
    }

    // the engine has no word any more: it stays as typed
    pub(super) fn owed_stays(&mut self) -> bool {
        let Some(owed) = &mut self.owed else { return false };
        owed.done.push_str(&std::mem::take(&mut owed.word));
        true
    }

    /// ⌫ would take a letter owed, not one of the field's: no deletion to put back.
    pub(crate) fn owed_takes_back(&self) -> bool {
        self.owed.as_ref().is_some_and(|o| !o.done.is_empty() || !o.word.is_empty())
    }

    /// The field cleared: the word it has goes too, and with it what was owed to it.
    pub(crate) fn owe_nothing(&mut self) {
        self.owed = None;
    }

    // ⌫ on what is owed; false where it is the field's
    pub(super) fn owed_back(&mut self) -> bool {
        self.owed_stays() && self.owed.as_mut().is_some_and(|o| o.done.pop().is_some())
    }
}
