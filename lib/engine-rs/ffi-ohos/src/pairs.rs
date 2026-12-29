//! 括号和引号成对输入 on HarmonyOS: `board`'s pairs, under the rules at the top of `editing`. A pair goes in with the cursor
//! after it, and the cursor steps into it once the field shows it. And what the keyboard asks of the field for a key.
use super::{Editing, FieldEdit, READ_LATE_MS, Read, edit};
use youmo_board::auto_pairs::{closer_of, is_pair, opener_of, quote_closer};

/// A pair put in, the cursor not in it yet.
#[derive(Clone, Copy, Debug)]
pub(super) struct Put {
    /// The place after it.
    past: i32,
    closer: u16,
    when: i64,
    /// Nothing followed the cursor, whose place was sure: the place in the pair can do no harm.
    last: bool,
}

/// What the field is asked before a key's writes: each is a call into its app.
#[cfg_attr(target_env = "ohos", napi_derive_ohos::napi(object))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Asks {
    /// Its text before the cursor, and its cursor.
    pub before: bool,
    pub after: bool,
}

fn units(text: &str) -> Vec<u16> {
    text.encode_utf16().collect()
}

impl Editing {
    // whether [text] opens a pair (or is a whole one), or closes the one the cursor is in
    fn pairs(&self, text: &str) -> bool {
        let text = units(text);
        let Some(&first) = text.first() else { return false };
        (text.len() == 1 && closer_of(first).is_some()) || is_pair(&text) || self.closes(&text)
    }

    // a whole pair never closes: `""` inside `"|"` nests, as `board` types it
    fn closes(&self, text: &[u16]) -> bool {
        let top = self.session.pairs.top();
        !is_pair(text) && top.is_some() && (Some(text[0]) == top || (text.len() == 1 && quote_closer(text[0]) == top))
    }

    // the end of [commit] that may open or close a pair, empty for none: the mark a mark's key [key] typed, after a
    // candidate or before English's space (Android is given the candidate and the mark apart), or all of a pick
    fn mark<'a>(&self, commit: &'a str, word: &str, key: &str) -> &'a str {
        let mut mark = commit;
        if key.len() == 1 && key.as_bytes()[0].is_ascii_punctuation() {
            mark = commit.trim_end_matches(' ').char_indices().next_back().map_or("", |(at, _)| &commit[at..]);
        }
        if word.is_empty() && self.pairs(mark) { mark } else { "" }
    }

    /// Before [answer](Self::answer).
    pub fn answer_asks(&self, commit: &str, delete: i32, word: &str, key: &str, pairing: bool) -> Asks {
        let after = pairing && !self.mark(commit, word, key).is_empty();
        Asks {
            before: after || self.owed.is_some() || self.put.is_some() || self.deletes(commit, delete, word) > 0,
            after,
        }
    }

    /// [reply](Self::reply) to the key [key], which types [typed], its mark paired where [pairing]. [after]: the field's
    /// text after the cursor, None where not read.
    #[allow(clippy::too_many_arguments)]
    pub fn answer(
        &mut self,
        commit: &str,
        delete: i32,
        word: &str,
        key: &str,
        typed: &str,
        pairing: bool,
        read: Read,
        after: Option<&str>,
    ) -> Vec<FieldEdit> {
        self.let_go = false;
        if self.owed.is_some() {
            return self.reply(commit, delete, word, typed, read);
        }
        if delete <= 0 && format!("{commit}{word}") == self.word {
            self.word = word.to_string();
            return Vec::new();
        }
        let mark = if pairing { self.mark(commit, word, key) } else { "" };
        let rest = &commit[..commit.len() - mark.len()];
        let put = self.put.take();
        self.begin();
        self.cleared.edited();
        let alone = rest.is_empty() && word.is_empty() && delete <= 0 && self.word.is_empty();
        if let Some(put) = put {
            if alone && !mark.is_empty() && self.closes(&units(mark)) {
                // the cursor is after it already, or the field took neither
                self.close_past(mark);
                return self.made();
            }
            self.step_in(put, read, true);
        }
        let (sure, fresh) = (self.there(read), alone && self.settled());
        if !alone {
            self.change_to(rest, delete, word, typed, read);
        }
        if self.let_go || mark.is_empty() {
            return self.made();
        }
        if !self.type_mark(mark, sure, fresh, read, after) {
            self.change_to(mark, 0, "", mark, Read::default());
        }
        self.made()
    }

    /// Text past the engine, at the cursor: a pair's mark paired where [pairing].
    pub fn type_text(&mut self, text: &str, pairing: bool, read: Read, after: Option<&str>) -> Vec<FieldEdit> {
        self.answer(text, 0, "", "", text, pairing, read, after)
    }

    /// [text] in place of [replacing], the last press's of a run on one nine key: that stays where it is not what is read
    /// just before the cursor. An opening mark goes with its closer, as by ⌫; [erase_asks](Self::erase_asks) before.
    pub fn replace(
        &mut self,
        text: &str,
        replacing: &str,
        pairing: bool,
        read: Read,
        after: Option<&str>,
    ) -> Vec<FieldEdit> {
        // a pair typed whole, its step inside still waiting
        let replacing = match replacing.chars().next() {
            Some(first) if self.put.is_some() && is_pair(&units(replacing)) => &replacing[..first.len_utf8()],
            _ => self.session.before_cursor(replacing),
        };
        let at = self.session.selection.latest().start;
        let empty = match self.put {
            Some(put) => self.shows(put, read),
            None => self.session.pairs.opened_at(at) && read.before.is_some_and(|b| b.ends_with(replacing)),
        };
        if pairing && empty && self.pairs(replacing) {
            let mut made = self.erase(pairing, read, after);
            self.begin();
            self.word.clear();
            self.insert(text);
            made.extend(self.made());
            return made;
        }
        let put = self.put.take();
        self.begin();
        self.cleared.edited();
        self.let_go = false;
        if let Some(put) = put {
            self.step_in(put, read, true);
        }
        let n = replacing.chars().count() as i32;
        if let Some(before) = self.known(n, read).filter(|b| n > 0 && b.ends_with(replacing)) {
            self.delete(n, &before);
        }
        self.word.clear();
        self.insert(text);
        self.made()
    }

    /// Before [erase](Self::erase).
    pub fn erase_asks(&self, pairing: bool) -> Asks {
        let at = self.session.selection.latest().start;
        Asks { before: true, after: pairing && (self.put.is_some() || self.session.pairs.opened_at(at)) }
    }

    /// ⌫: the selection, or the one character before the cursor, an empty pair with its closer.
    pub fn erase(&mut self, pairing: bool, read: Read, after: Option<&str>) -> Vec<FieldEdit> {
        self.expire();
        if self.owed_back() {
            return Vec::new();
        }
        let put = self.put.take();
        let mut gone = Vec::new();
        let mut before = read.before;
        if let Some(put) = put {
            self.begin();
            if pairing && self.shows(put, read) {
                self.session.pairs.forget_top();
                self.delete(1, read.before.unwrap_or_default());
                before = before.and_then(|b| b.strip_suffix(|_: char| true));
                gone = self.made();
            } else {
                self.forget_pairs();
            }
        } else if pairing && self.there(read) {
            let after = after.map(units);
            self.begin();
            self.session.editor.around = Some((units(read.before.unwrap_or_default()), after));
            // the closer, one unit
            self.session.editor.count = 1;
            self.session.backspace_pair();
            self.session.editor.around = None;
            gone = self.made();
        }
        gone.extend(self.backspace(before));
        gone
    }

    /// A pair is in, the cursor not in it, or a word is owed ([owes](Self::owes)): as the field tells its cursor, or before Return, it is read for
    /// [step](Self::step).
    pub fn steps(&self) -> bool {
        self.put.is_some() || self.owes()
    }

    /// Into the pair put in last, if the field shows it; [typing]: something is typed next, whatever it shows.
    pub fn step(&mut self, read: Read, typing: bool) -> Vec<FieldEdit> {
        if self.owed.is_some() {
            self.expire();
            self.session.editor.made.clear();
            if !self.pay(read) && (typing || !self.waits()) {
                self.pay_unsure();
            }
            return self.made();
        }
        let Some(put) = self.put.take() else { return Vec::new() };
        self.session.editor.made.clear();
        self.step_in(put, read, typing);
        self.made()
    }

    /// The engine counts an opening “: where this falls, its count is to start anew.
    pub fn quote_open(&self) -> bool {
        self.session.pairs.quote_open()
    }

    pub fn quote_left_open(&self) -> bool {
        self.session.quote_left_open()
    }

    pub(super) fn forget_pairs(&mut self) {
        self.session.pairs.forget();
        self.put = None;
        self.stepped = None;
        self.inside = false;
    }

    fn step_in(&mut self, put: Put, read: Read, typing: bool) {
        let within = put.past - 1;
        let late = (self.session.clock)() - put.when > READ_LATE_MS;
        if self.shows(put, read) {
            self.session.editor.made.push(edit("move", String::new(), -1));
            self.stepped = Some(within);
        } else if !typing {
            self.put = Some(put);
            return;
        } else if put.last && !late && read.cursor == Some(put.past - 2) {
            self.session.editor.made.push(FieldEdit { to: within, ..edit("select", String::new(), within) });
        } else {
            self.forget_pairs();
            // long after, it is what the field made of the pair
            if let Some(at) = read.cursor.filter(|_| late) {
                self.session.selection.reset_to(at, at);
                self.unheard = false;
                self.own.clear();
            }
            return;
        }
        self.session.selection.predict(within, within);
        self.own.pop();
    }

    // the field has the pair, the cursor after it
    fn shows(&self, put: Put, read: Read) -> bool {
        let pair = [opener_of(put.closer).unwrap_or_default(), put.closer];
        read.cursor == Some(put.past) && read.before.is_some_and(|b| b.ends_with(&String::from_utf16_lossy(&pair)))
    }

    // the cursor is where the writes made here leave it
    fn there(&self, read: Read) -> bool {
        let told = self.settled() && !self.unheard;
        read.cursor.map_or(told, |c| c == self.session.selection.latest().start)
    }

    // the closer typed right after its opener
    fn close_past(&mut self, mark: &str) {
        let text = units(mark);
        let past = self.session.selection.clone();
        self.session.editor.around = Some((Vec::new(), self.session.pairs.top().map(|c| vec![c])));
        self.session.type_paired(&text[..1]);
        self.session.editor.around = None;
        self.session.editor.made.clear();
        self.session.selection = past;
        self.inside = false;
        self.insert(&String::from_utf16_lossy(&text[1..]));
    }

    // after [change_to], false: to be written as any text. As the key came [sure]: the cursor was where reckoned, [fresh]:
    // and every write told, and none is made for the key before this
    fn type_mark(&mut self, mark: &str, sure: bool, fresh: bool, read: Read, after: Option<&str>) -> bool {
        let text = units(mark);
        let (closing, top) = (self.closes(&text), self.session.pairs.top());
        // a field that gives no text, though its cursor is past some
        let silent = fresh && read.before.is_none_or(str::is_empty) && read.cursor.is_none_or(|c| c != 0);
        let after = match after {
            _ if closing && self.inside && !fresh => top.map(|c| vec![c]),
            Some(a) if !silent && (sure || !closing) => Some(units(a)),
            _ => None,
        };
        let last = sure && after.as_ref().is_some_and(Vec::is_empty);
        let before = if fresh { read.before.unwrap_or(&self.own) } else { &self.own };
        self.session.editor.around = Some((units(before), after));
        let (was, made) = (self.session.selection.clone(), self.session.editor.made.len());
        let done = self.session.type_paired(&text);
        self.session.editor.around = None;
        if !done {
            return false;
        }
        self.word.clear();
        self.stepped = None;
        self.inside = false;
        let opened = self.session.editor.made[made].kind == "insert";
        let closer = if opened { closer_of(text[0]) } else { top }.unwrap_or_default();
        if opened {
            // its step back into the pair waits
            self.session.editor.made.pop();
            let past = was.latest().start + 2;
            self.session.selection = was;
            self.session.selection.predict(past, past);
            self.own.push_str(&String::from_utf16_lossy(&[text[0], closer]));
            self.put = Some(Put { past, closer, when: (self.session.clock)(), last });
        } else {
            self.own.push_str(&String::from_utf16_lossy(&[&[closer], &text[1..]].concat()));
        }
        true
    }

    /// The field told [at].
    pub(super) fn step_told(&mut self, at: i32) {
        if self.session.pairs.top().is_none() {
            return self.forget_pairs();
        }
        if self.stepped == Some(at) && self.session.selection.latest().range_equals(at, at) {
            self.session.selection.reset_to(at, at);
            self.stepped = None;
            self.inside = true;
        }
    }
}
