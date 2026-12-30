//! A held candidate's menu for the keyboards past Android: its lines worded as Android's, a tap on one by its id, what
//! it did said with its undo. A long press's act goes through the host, as a key, so the bar shows what it changed.

use crate::typist::{Reply, Typist, describe, in_host};
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use youmo_board::candidate_menu::{self, Act, Line, NOT_DONE, Said};
use youmo_engine::learn::Code;
use youmo_engine::learn::control::learning_op::{
    BlockScope, CandidateAct as Press, Menu, MenuItem, NO_UNDO, Why, WordKind,
};
use youmo_engine::learn::control::{LearningOp, LearningResult};
use youmo_engine::learn::habit_ranker::Tier;
use youmo_engine::runtime::im;
use youmo_engine::runtime::keyboard::AGAIN;
use youmo_engine::text::{lossy, u16s};
use youmo_engine_ffi::{
    CandidateAct, RsCandidateAct, RsHostOut, RsLearningOp, RsLearningResult, RsMenu, RsOnCandidate, RustHost,
    TextShown, Time, Utf16,
};
use youmo_host::key::KeySyms;

/// A line of the menu: tapped, [Typist::menu_act] by [id] and [then] in the lines' place, none closing the menu. Not
/// [enabled]: a line to read. [listed]: it takes the word out of 自定义短语 or 常用词, which writes a file of the app's.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct MenuLine {
    pub id: i32,
    pub label: String,
    pub enabled: bool,
    /// It gives a text for the clipboard ([MenuDone::copy]).
    pub copies: bool,
    pub listed: bool,
    pub then: Vec<MenuLine>,
}

/// What a tap did: [said] shown as a notice (empty for none), with 撤销 where [undo] is not 0 ([Typist::undo_act]);
/// [copy] to the clipboard.
#[derive(Clone, Debug, PartialEq)]
pub struct MenuDone {
    pub reply: Reply,
    pub said: String,
    pub undo: i64,
    pub copy: Option<String>,
}

/// The menu last asked for: its lines' acts by their ids, which go on from the last menu's, so one of that does not act here.
#[derive(Default)]
pub(crate) struct Held {
    acts: Vec<Option<Act>>,
    first: i32,
    // [Typist::lists] as it was asked
    list: u64,
}

const UNDO_GONE: &str = "已经撤销不了了";
const UNSAVED: &str = "没存下：腾出空间，再试一次";
const IN_MEMORY: &str = "没存下：键盘重启后就没了，请腾出空间";
const SAVED_IN_PART: &str = "没全存下：键盘重启后可能只做成一半，请腾出空间";
const UNDO_UNSAVED: &str = "撤销没存下：键盘重启后可能变回去，请腾出空间";
const UNDO_FAILED: &str = "没撤销成：学到的词现在存不下";

// what is said of an act the disk refused, by what taking it back answered
pub(crate) fn refused_words(taken_back: &RsLearningResult) -> &'static str {
    match taken_back {
        RsLearningResult::Done { .. } => UNSAVED,
        // the file has a part of the act, and refused to have it taken off
        RsLearningResult::Failed => SAVED_IN_PART,
        // other changes wait unwritten too: they would go with it
        _ => IN_MEMORY,
    }
}

/// The app's wording (values-zh-rCN) by its resource's name; a plural's is its one Chinese form.
pub(crate) const WORDS: [(&str, &str); 47] = [
    ("learning_delete", "删除"),
    ("learning_forget", "忘掉学到的"),
    ("learning_block", "屏蔽"),
    ("learning_pin", "固定首位"),
    ("learning_unpin", "取消固定"),
    ("learning_demote", "往后排"),
    ("learning_undemote", "取消往后排"),
    ("learning_delete_phrase", "从自定义短语中删除"),
    ("learning_delete_common_word", "从常用词中删除"),
    ("learning_no_predict", "不再联想"),
    ("learning_why", "为什么排在这"),
    ("learning_block_everywhere", "以后打字、手写、语音、联想都不再出现「%1$s」。"),
    ("learning_block_under_code", "打这串码不再出现「%1$s」；别的编码、别的输入法照旧。"),
    ("learning_block_confirm", "确定屏蔽"),
    ("learning_why_pinned", "固定了：在这串键下总排第一"),
    ("learning_why_demoted", "你让它在这串键下往后排了，选它一次就恢复"),
    ("learning_why_first_here", "在这个前文后面连着选过两次"),
    ("learning_why_across", "你常改选它、最近用得多"),
    ("learning_why_alone", "你打过的词，按声母读出"),
    ("learning_why_strokes", "你打过的词，按每个字的笔顺认出来"),
    ("learning_why_floored", "在简拼下改选过它"),
    ("learning_why_lifted", "这种键盘上打全时常选它"),
    ("learning_why_mine", "你的词"),
    ("learning_why_imported", "来自导入的词"),
    ("learning_why_long", "你词库里的句子，打了开头就给出"),
    ("learning_why_dictionary", "词库自带的顺序"),
    ("learning_why_prediction", "联想：常跟在前一个词后面"),
    ("learning_why_unknown", "说不出原因"),
    ("learning_why_used", "最近在这串键下用过 %d 次"),
    ("learning_why_remembered", "你在%1$s里记住的词，最近在这串键下用过 %2$d 次"),
    ("learning_why_phrase", "这段话你完整打过 %d 次"),
    ("learning_copy_report", "复制给开发者"),
    ("learning_report_copied", "已复制：这串键的候选和次数，不含你打的别的内容"),
    ("learning_done_delete", "已删除「%1$s」"),
    ("learning_done_forget", "已忘掉「%1$s」学到的"),
    ("learning_done_block", "已屏蔽「%1$s」"),
    ("learning_done_pin", "已固定「%1$s」"),
    ("learning_done_unpin", "已取消固定「%1$s」"),
    ("learning_done_demote", "已把「%1$s」往后排"),
    ("learning_done_undemote", "已取消往后排「%1$s」"),
    ("learning_done_delete_phrase", "已从自定义短语中删除「%1$s」"),
    ("learning_done_delete_common_word", "已从常用词中删除「%1$s」"),
    ("learning_done_no_predict", "不再联想「%1$s」"),
    ("learning_not_done", "候选已经变了，没做"),
    ("learning_undo_gone", UNDO_GONE),
    ("learning_undo_failed", UNDO_FAILED),
    ("cancel", "取消"),
];

/// The input methods that remember words, as Android names them.
pub const TABLES: [(&str, &str); 8] = [
    (im::WUBI, "五笔"),
    (im::WUBI98, "五笔98"),
    (im::WUBI_PINYIN, "五笔拼音"),
    (im::WUBI_PINYIN98, "五笔拼音98"),
    (im::CANGJIE, "仓颉"),
    (im::ZIRANMA, "自然码"),
    (im::ERBI, "二笔"),
    (im::STROKE, "笔画"),
];

/// The table [im]'s name, [im] itself for one not known here.
pub(crate) fn table_name(im: &str) -> String {
    of(&TABLES, im).unwrap_or(im).to_string()
}

fn of<'a>(words: &[(&str, &'a str)], key: &str) -> Option<&'a str> {
    words.iter().find(|w| w.0 == key).map(|w| w.1)
}

// the arguments there are, in order: the text, the input method's name, the count
fn say(said: &Said) -> String {
    let named = |i: &Vec<u16>| of(&TABLES, &lossy(i)).map_or_else(|| lossy(i), str::to_string);
    let args = [said.text.as_ref().map(|t| lossy(t)), said.im.as_ref().map(named), said.count.map(|c| c.to_string())];
    let mut out = of(&WORDS, said.key).unwrap_or(said.key).to_string();
    for (i, arg) in args.iter().flatten().enumerate() {
        let i = i + 1;
        let place = ["%d".to_string(), format!("%{i}$s"), format!("%{i}$d")].into_iter().find(|p| out.contains(p));
        if let Some(p) = place {
            out = out.replacen(&p, arg, 1);
        }
    }
    out
}

fn menu_of(m: RsMenu) -> Menu {
    let tier = |name: &str| {
        use Tier::*;
        let all = [Pinned, FirstHere, Across, Alone, Used, Floored, Lifted, Mine, Dictionary, Imported];
        all.into_iter().find(|t| t.name() == name)
    };
    let item = |name: &String| {
        Some(match name.as_str() {
            "DELETE" => MenuItem::Delete,
            "BLOCK" => MenuItem::Block,
            "PIN" => MenuItem::Pin,
            "UNPIN" => MenuItem::Unpin,
            "DEMOTE" => MenuItem::Demote,
            "UNDEMOTE" => MenuItem::Undemote,
            "DELETE_PHRASE" => MenuItem::DeletePhrase,
            "DELETE_COMMON_WORD" => MenuItem::DeleteCommonWord,
            "NO_PREDICT" => MenuItem::NoPredict,
            "WHY" => MenuItem::Why,
            _ => return None,
        })
    };
    Menu {
        text: m.text.0,
        kind: match m.kind.as_str() {
            "MINE" => WordKind::Mine,
            "ADDED" => WordKind::Added,
            "IMPORTED" => WordKind::Imported,
            _ => WordKind::Dictionary,
        },
        items: m.items.iter().filter_map(item).collect(),
        why: m.why.map(|w| Why {
            tier: w.tier.as_deref().and_then(tier),
            uses: w.uses,
            code: w.code.map(|c| Code::new(c.kind.0, c.keys.0)),
            whole: w.whole.0,
            remembered: w.remembered,
            long: w.long,
            demoted: w.demoted,
        }),
        scope: if m.scope == "UNDER_CODE" { BlockScope::UnderCode } else { BlockScope::Everywhere },
    }
}

// a menu's op, on a candidate always
fn op_of(op: &LearningOp) -> Option<RsLearningOp> {
    let (LearningOp::OnCandidate(on) | LearningOp::OnPage(on)) = op else { return None };
    let act = match on.act {
        Press::Menu => RsCandidateAct::Menu,
        Press::Delete => RsCandidateAct::Delete,
        Press::Block => RsCandidateAct::Block,
        Press::Pin => RsCandidateAct::Pin,
        Press::Unpin => RsCandidateAct::Unpin,
        Press::Demote => RsCandidateAct::Demote,
        Press::Undemote => RsCandidateAct::Undemote,
        Press::NoPredict => RsCandidateAct::NoPredict,
        Press::Report => RsCandidateAct::Report,
    };
    Some(on_candidate(act, on.index, &on.text, matches!(op, LearningOp::OnPage(_))))
}

fn on_candidate(act: RsCandidateAct, index: i32, text: &[u16], paged: bool) -> RsLearningOp {
    let on = RsOnCandidate { act, index, text: Utf16(text.to_vec()) };
    if paged { RsLearningOp::OnPage { on } } else { RsLearningOp::OnCandidate { on } }
}

// the host's part of a learning op: the text as it shows it, and a long press's event through it
pub(crate) struct InHost {
    host: Arc<RustHost>,
    time: Time,
    outs: Mutex<Vec<RsHostOut>>,
}

impl InHost {
    pub(crate) fn new(host: Arc<RustHost>, time: Time) -> InHost {
        InHost { host, time, outs: Mutex::default() }
    }
}

impl TextShown for InHost {
    fn shown(&self, text: Utf16) -> Utf16 {
        self.host.shown_text(self.time, text.lossy()).unwrap_or(text)
    }
}

impl CandidateAct for InHost {
    fn act(&self, event: i32, index: i32, text: Utf16) -> bool {
        match self.host.act_on_candidate(self.time, index, event, text.lossy()) {
            Ok(out) => {
                let did = out.answer;
                self.outs.lock().unwrap_or_else(|p| p.into_inner()).push(out);
                did
            }
            Err(_) => false,
        }
    }
}

impl Typist {
    /// The menu of the candidate [index] shown as [text]: on the page shown if [paged], else of the whole list. Empty
    /// where it has none (a mark's or quick input's entry, a list that changed) and in a field not to learn from.
    pub fn menu(&mut self, index: i32, text: &str, paged: bool, learning: bool) -> Result<Vec<MenuLine>, String> {
        self.menu.first += self.menu.acts.len() as i32;
        self.menu.acts.clear();
        if !learning || self.shown_now().quick_phrase {
            return Ok(Vec::new());
        }
        let (result, _) = self.learn(on_candidate(RsCandidateAct::Menu, index, &u16s(text), paged))?;
        let RsLearningResult::Menu { menu } = result else { return Ok(Vec::new()) };
        self.menu.list = self.lists();
        let lines = candidate_menu::lines(&LearningResult::Menu(menu_of(menu)), index, &u16s(text), paged);
        Ok(lines.unwrap_or_default().into_iter().map(|l| self.numbered(l)).collect())
    }

    /// A hardware keyboard's Shift+Delete: the page's highlighted candidate deleted or what it learned forgotten, as its
    /// menu's line does (Android's `forgetHighlighted`). None where none is highlighted or it has no such line.
    pub fn forget_highlighted(&mut self, learning: bool) -> Result<Option<MenuDone>, String> {
        self.forget_at(self.shown_now().page_cursor, learning)
    }

    /// The same of the candidate at [index] of the page.
    pub fn forget_at(&mut self, index: i32, learning: bool) -> Result<Option<MenuDone>, String> {
        let shown = self.shown_now();
        let Some(text) = usize::try_from(index).ok().and_then(|i| shown.candidates.get(i)) else { return Ok(None) };
        if !learning || shown.quick_phrase {
            return Ok(None);
        }
        let text = u16s(text);
        let (result, _) = self.learn(on_candidate(RsCandidateAct::Menu, index, &text, true))?;
        let RsLearningResult::Menu { menu } = result else { return Ok(None) };
        let Some(Act::Learn(op, done)) =
            candidate_menu::forget(&LearningResult::Menu(menu_of(menu)), index, &text, true)
        else {
            return Ok(None);
        };
        let Some(op) = op_of(&op) else { return Ok(None) };
        let refused = self.refused();
        let (result, reply) = self.learn(op)?;
        Ok(Some(match result {
            RsLearningResult::Done { undo } => self.acted(&done, undo, reply, refused)?,
            _ => MenuDone { reply, said: say(&Said { key: NOT_DONE, ..Said::default() }), undo: NO_UNDO, copy: None },
        }))
    }

    // an act [done], or what the disk refused of it taken back at once: gone from the list here and back at the next
    // start, it could not be tried again. [refused] before the act.
    fn acted(&mut self, done: &Said, undo: i64, reply: Reply, refused: i32) -> Result<MenuDone, String> {
        if self.refused() <= refused {
            return Ok(MenuDone { reply, said: say(done), undo, copy: None });
        }
        let (result, reply) = self.learn(RsLearningOp::Undo { token: undo })?;
        Ok(MenuDone { reply, said: refused_words(&result).to_string(), undo: NO_UNDO, copy: None })
    }

    fn numbered(&mut self, line: Line) -> MenuLine {
        let (id, label, enabled) = (self.menu.first + self.menu.acts.len() as i32, say(&line.label), line.enabled);
        let copies = matches!(line.act, Some(Act::Report(..)));
        let listed = matches!(line.label.key, "learning_delete_phrase" | "learning_delete_common_word");
        self.menu.acts.push(line.act);
        MenuLine {
            id,
            label,
            enabled,
            copies,
            listed,
            then: line.then.into_iter().flatten().map(|l| self.numbered(l)).collect(),
        }
    }

    /// A tap on the line [id] of the menu last asked for; said not done once the list was told anew, as Android's menu has
    /// gone by then: the word may be at the same place in a list of other keys.
    pub fn menu_act(&mut self, id: i32) -> Result<MenuDone, String> {
        let none = MenuDone { reply: self.shown_now(), said: String::new(), undo: NO_UNDO, copy: None };
        let not_done = || say(&Said { key: NOT_DONE, ..Said::default() });
        let at = usize::try_from(id - self.menu.first).ok().filter(|_| self.menu.list == self.lists());
        let Some(act) = at.and_then(|i| self.menu.acts.get(i)).cloned() else {
            return Ok(MenuDone { said: not_done(), ..none });
        };
        let (op, done, reports) = match &act {
            Some(Act::Learn(op, done)) => (op, done, false),
            Some(Act::Report(op, done)) => (op, done, true),
            // quick input's lines are not the engine's
            Some(Act::Phrase(_)) | None => return Ok(none),
        };
        let Some(op) = op_of(op) else { return Ok(none) };
        if matches!(done.key, "learning_done_delete_phrase" | "learning_done_delete_common_word") {
            return self.delete_listed(op, done);
        }
        let refused = self.refused();
        let (result, reply) = self.learn(op)?;
        Ok(match result {
            RsLearningResult::Done { undo } if !reports => self.acted(done, undo, reply, refused)?,
            RsLearningResult::Text { text } if reports => {
                MenuDone { reply, said: say(done), undo: NO_UNDO, copy: Some(text.lossy()) }
            }
            _ => MenuDone { reply, said: not_done(), ..none },
        })
    }

    // out of the user's own list, no undo; one not written stays in it
    fn delete_listed(&mut self, op: RsLearningOp, done: &Said) -> Result<MenuDone, String> {
        let refused = self.listener.lists_refused();
        let unkept = self.listener.unkept.load(Ordering::Relaxed);
        let (result, reply) = self.learn(op)?;
        let said = if self.listener.lists_refused() > refused {
            // said here, and of no learned word
            self.listener.unkept.store(unkept, Ordering::Relaxed);
            UNSAVED.to_string()
        } else if matches!(result, RsLearningResult::Done { .. }) {
            say(done)
        } else {
            say(&Said { key: NOT_DONE, ..Said::default() })
        };
        Ok(MenuDone { reply, said, undo: NO_UNDO, copy: None })
    }

    /// 撤销 of the act whose [MenuDone::undo] was [token].
    pub fn undo_act(&mut self, token: i64) -> Result<MenuDone, String> {
        let refused = self.refused();
        let (result, reply) = self.learn(RsLearningOp::Undo { token })?;
        let said = match result {
            RsLearningResult::Done { .. } if self.refused() > refused => UNDO_UNSAVED,
            RsLearningResult::Unavailable => UNDO_GONE,
            RsLearningResult::Failed => UNDO_FAILED,
            _ => "",
        };
        Ok(MenuDone { reply, said: said.to_string(), undo: NO_UNDO, copy: None })
    }

    /// Whether [undo_act](Self::undo_act) of [token] can still be done, for a 撤销 that stays on offer while the user types.
    pub fn undo_holds(&self, token: i64) -> Result<bool, String> {
        self.engine.undo_holds(&self.time(), token).map_err(|e| describe(&e))
    }

    // [op] in the input method typed with, and what is shown after
    fn learn(&mut self, op: RsLearningOp) -> Result<(RsLearningResult, Reply), String> {
        let time = self.time();
        // what is predicted changed without an event of the session's: it shows its list again
        let anew = match &op {
            RsLearningOp::Undo { .. } => true,
            RsLearningOp::OnCandidate { on } | RsLearningOp::OnPage { on } => on.act == RsCandidateAct::NoPredict,
            _ => false,
        };
        let within = Arc::new(InHost::new(self.host.clone(), time));
        let im = Some(in_host(self.method()).to_string());
        let result = self.engine.learning(time, im, op, Some(within.clone()), Some(within.clone()));
        let acted = std::mem::take(&mut *within.outs.lock().unwrap_or_else(|p| p.into_inner()));
        let mut reply = self.told(acted.into_iter().map(Ok))?;
        let result = result.map_err(|e| describe(&e))?;
        if anew && result != RsLearningResult::Unavailable {
            reply = self.press(KeySyms::from_unicode(AGAIN), None)?;
        }
        Ok((result, reply))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    // a new one stops the build here: a line the engine offers was once lost on the way, and nothing said so
    #[test]
    fn every_line_the_engine_offers_comes_through() {
        let next = |m: MenuItem| match m {
            MenuItem::Delete => Some(MenuItem::Block),
            MenuItem::Block => Some(MenuItem::Pin),
            MenuItem::Pin => Some(MenuItem::Unpin),
            MenuItem::Unpin => Some(MenuItem::Demote),
            MenuItem::Demote => Some(MenuItem::Undemote),
            MenuItem::Undemote => Some(MenuItem::DeletePhrase),
            MenuItem::DeletePhrase => Some(MenuItem::DeleteCommonWord),
            MenuItem::DeleteCommonWord => Some(MenuItem::NoPredict),
            MenuItem::NoPredict => Some(MenuItem::Why),
            MenuItem::Why => None,
        };
        let items: Vec<_> = std::iter::successors(Some(MenuItem::Delete), |m| next(*m)).collect();
        let menu = Menu {
            text: u16s("字"),
            kind: WordKind::Mine,
            items: items.clone(),
            why: None,
            scope: BlockScope::Everywhere,
        };
        let RsLearningResult::Menu { menu } = LearningResult::Menu(menu).into() else { panic!("a menu") };
        assert_eq!(menu_of(menu).items, items);
    }
}
