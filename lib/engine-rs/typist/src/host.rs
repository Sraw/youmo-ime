//! The typist's host: the Rust host Android runs (`RustHost`), one input context always focused, what it tells
//! gathered into the keyboard's [Reply]. Its large data is read where first needed, as Android's.

use crate::typist::{CONTEXT, Level, PackListener, Reply, WordPage};
use std::collections::HashMap;
use std::io::ErrorKind;
use std::sync::Arc;
use youmo_engine::text::lossy;
use youmo_engine_ffi::{
    EngineError, RsCandidateEntry, RsFormattedText, RsHostEvent, RsHostOut, RsHostSetup, RsHostStrings, RsLayoutHint,
    RsModuleData, RsModuleFiles, RsModuleInputs, RsNineKeys, RsPlatformFacts, RsQuickPhraseEntry, RsQuickPhraseUsed,
    RustEngine, RustHost, Time, Utf16, open_host,
};
use youmo_host::formatted_text::TextFormatFlag;
use youmo_host::host_core::HostSetup;
use youmo_host::key::KeySyms;
use youmo_host::module_configs::{self, CHTTRANS, PUNCTUATION};
use youmo_host::punctuation::{Punctuation, PunctuationProfile};
use youmo_host::quickphrase_book::{DIR, MINE, QuickPhraseEntry, USED, files};
use youmo_host::status_area::StatusArea;
use youmo_pack::source::read_exact_at;

/// 繁體's OpenCC data and Unicode input's names, by their names in the data: none, no such conversion or input.
pub const OPENCC: &str = "engine/opencc-s2tw.data";
pub const CHAR_SELECT: &str = "unicode/charselectdata";

macro_rules! built_in {
    ($path:literal) => {
        ($path, include_bytes!(concat!("../../../../app/src/main/host-assets/pkgdata/", $path)).as_slice())
    };
}
// the app's built-in tables Android's host reads
const PUNCTUATION_TABLE: &str = include_str!("../../../../app/src/main/host-assets/pkgdata/punctuation/punc.mb.zh_CN");
const QUICK_PHRASES: [(&str, &[u8]); 3] = [
    built_in!("data/quickphrase.d/emoji.mb"),
    built_in!("data/quickphrase.d/latex.mb"),
    built_in!("data/quickphrase.d/emoji-eac.mb"),
];

// the app's host strings (values-zh-rCN, `host_…`), in RsHostStrings' orders
pub(crate) fn strings() -> RsHostStrings {
    let of = |s: &[&str]| s.iter().map(|s| s.to_string()).collect();
    RsHostStrings {
        default_group: "默认".into(),
        half: "（半角）".into(),
        offers: of(&[
            "忘记词汇",
            "以自定义短语的方式置顶",
            "从自定义短语中删除",
            "不再显示这个词",
            "从自定义短语中删除",
            "从常用词中删除",
            "往后排",
            "取消往后排",
        ]),
        tips: of(&[
            "标点: 已启用全角标点。",
            "标点: 全角标点已禁用。",
            "切换到繁体中文: 已启用繁体中文。",
            "切换到简体中文: 已启用简体中文。",
        ]),
        quick_phrase_aux: "快速输入: ".into(),
        quick_phrase_add: "＋添加".into(),
        quick_phrase_hint: "打关键词，或点＋添加自己的".into(),
        unicode_aux: "Unicode：".into(),
        unicode_hint: "打英文名（arrow）或编码（2192）找字符".into(),
        char_names: of(&[
            "中日韩统一表意文字-%X",
            "韩文音节 %s",
            "<非专用高半代理区>",
            "<专用高半代理区>",
            "<低半代理区>",
            "<专用区>",
            "西夏文表意文字-%X",
            "<15 号平面专用区>",
            "<16 号平面专用区>",
            "<未指派>",
        ]),
    }
}

struct ModuleData(Arc<PackListener>);

impl ModuleData {
    fn read(&self, name: &str) -> Option<Vec<u8>> {
        let read = self.0.source.open_region(name).and_then(|(f, r)| {
            let mut out = vec![0; r.length as usize];
            read_exact_at(&f, &mut out, r.offset)?;
            Ok(out)
        });
        let level = |e: &std::io::Error| if e.kind() == ErrorKind::NotFound { Level::Info } else { Level::Warn };
        read.inspect_err(|e| self.0.keep(level(e), "no host data", &e.to_string())).ok()
    }
}

impl RsModuleData for ModuleData {
    fn converter(&self) -> Option<Vec<u8>> {
        self.read(OPENCC)
    }

    fn char_select_data(&self) -> Option<Vec<u8>> {
        self.read(CHAR_SELECT)
    }
}

/// The files the host's modules keep, by Android's paths under its data directory.
#[derive(Default)]
pub(crate) struct UserFiles {
    texts: HashMap<String, String>,
    mine: Vec<QuickPhraseEntry>,
    used: HashMap<QuickPhraseEntry, i64>,
    // a built-in table turned off, by a file of its name and .disable
    disabled: HashMap<String, Vec<u8>>,
    // changed since the platform last took them
    pub unsaved: Vec<(String, String)>,
}

impl UserFiles {
    pub fn of(files: &[(String, Vec<u8>)]) -> UserFiles {
        let text = |b: &[u8]| String::from_utf8_lossy(b).into_owned();
        let mut out = UserFiles::default();
        for (path, bytes) in files {
            match path.strip_prefix(DIR).and_then(|p| p.strip_prefix('/')) {
                Some(MINE) => out.mine = files::parse_mine(bytes),
                Some(USED) => out.used = files::parse_used(&text(bytes)),
                Some(n) if n.ends_with(".disable") => drop(out.disabled.insert(path.clone(), Vec::new())),
                Some(_) => {}
                None => drop(out.texts.insert(path.clone(), text(bytes))),
            }
        }
        out
    }

    pub fn read(&self) -> RsModuleFiles {
        let text = |path: &str| self.texts.get(path).map(String::as_str);
        let punctuation = module_configs::punctuation(text(PUNCTUATION));
        let built_in = QUICK_PHRASES.iter().map(|(p, b)| (p.to_string(), b.to_vec())).collect();
        let rs = |e: &QuickPhraseEntry| RsQuickPhraseEntry::from(e.clone());
        RsModuleFiles {
            punctuation: PUNCTUATION_TABLE.to_string(),
            punctuation_enabled: punctuation.enabled,
            punctuation_enabled_in_terminal: punctuation.enabled_in_terminal,
            half_width_after_latin_or_number: punctuation.half_width_after_latin_or_number,
            type_paired_together: punctuation.type_paired_together,
            chttrans_enabled: module_configs::chttrans(text(CHTTRANS)),
            quick_phrase_dirs: vec![self.disabled.clone(), built_in],
            mine: self.mine.iter().map(rs).collect(),
            used: self.used.iter().map(|(e, &at)| RsQuickPhraseUsed { entry: rs(e), at }).collect(),
        }
    }

    fn save(&mut self, path: String, text: String) {
        self.unsaved.retain(|u| u.0 != path);
        self.unsaved.push((path, text));
    }

    fn conf_changed(&mut self, host: &RustHost, path: String) -> Result<(), EngineError> {
        if let Some(text) = host.conf(path.clone(), self.texts.get(&path).cloned())? {
            self.texts.insert(path.clone(), text.clone());
            self.save(path, text);
        }
        Ok(())
    }

    fn phrase_used(&mut self, entry: QuickPhraseEntry, at: i64) {
        self.used.insert(entry.unfiled(), at);
        let text = files::format_used(&self.used, &self.mine);
        self.save(format!("{DIR}/{USED}"), text);
    }
}

/// The host's `start_punctuation_keys` without one, for the settings to draw a key as the keyboard does: what each
/// punctuation key types under a Chinese input method, [conf] the text of `conf/punctuation.conf` (none where not kept).
pub fn punctuation_marks(conf: Option<&str>) -> Vec<(String, String)> {
    let (profile, config) = (PunctuationProfile::parse(PUNCTUATION_TABLE), module_configs::punctuation(conf));
    let marks = Punctuation::<i32>::new(profile, config, &mut StatusArea::new()).keys_with(true);
    marks.into_iter().map(|(k, v)| (lossy(&k), lossy(&v))).collect()
}

/// The host made over [engine] with every input method in its group, pinyin the first, its context not yet focused.
pub(crate) fn open(
    engine: &Arc<RustEngine>,
    listener: &Arc<PackListener>,
    time: Time,
    has_wubi98: bool,
) -> Result<Arc<RustHost>, EngineError> {
    let setup = RsHostSetup {
        profile: None,
        first_run: true,
        // its overlay is a second's name of the input method, which the keyboards show on their own
        show_input_method_information: false,
        auto_level: "HIGH".into(),
        strings: Some(strings()),
    };
    let modules = RsModuleInputs {
        files: UserFiles::default().read(),
        data: Some(Arc::new(ModuleData(listener.clone()))),
        // made where first needed, not at every open: an iOS keyboard that never opens quick input keeps the memory
        background: false,
    };
    let host = open_host(engine.clone(), time, setup, Some(modules))?.host;
    host.set_input_methods(time, HostSetup::available())?;
    let nine_keys = RsNineKeys::Named { name: "nine".into() };
    host.set_platform_facts(time, RsPlatformFacts { nine_keys, has_wubi98 })?;
    host.set_candidate_paging_mode(time, PAGED)?;
    Ok(host)
}

pub(crate) const BULK: i32 = 0;
pub(crate) const PAGED: i32 = 1;

/// [CONTEXT] active and focused, for good.
pub(crate) fn focus(host: &RustHost, time: Time, flags: i64) -> Result<[RsHostOut; 3], EngineError> {
    let active = host.activate(time, CONTEXT)?;
    Ok([active, host.set_capabilities(time, flags)?, host.focus(time, true)?])
}

fn text(t: &RsFormattedText) -> String {
    t.strings.iter().map(Utf16::lossy).collect()
}

fn corrected(t: &RsFormattedText) -> Vec<i32> {
    let mut at = 0;
    let mut out = Vec::new();
    for (s, flags) in t.strings.iter().zip(&t.flags) {
        let end = at + s.lossy().encode_utf16().count() as i32;
        if flags & TextFormatFlag::CORRECTED != 0 && end > at {
            out.extend([at, end - 1]);
        }
        at = end;
    }
    out
}

impl Reply {
    /// What an entry of the host's told, [self] what was shown until then and what went into the field so far.
    pub(crate) fn told(&mut self, out: RsHostOut, host: &RustHost, files: &mut UserFiles) -> Result<(), EngineError> {
        let mut failure = None;
        if let Some(a) = out.answered {
            failure = a.failure;
            self.predicting = a.predicting;
            self.syllables = a.syllables.iter().map(Utf16::lossy).collect();
            self.syllables_id = a.syllables_id;
            self.syllables_said = a.syllables_said.iter().map(Utf16::lossy).collect();
            self.singles_only = a.singles_only;
            self.aux_code_offered = a.aux_code_offered;
            self.aux_code_on = a.aux_code_on;
            self.inking = a.inking;
        }
        for e in out.events {
            match e {
                RsHostEvent::Commit { text, .. } => self.commit.push_str(&text.lossy()),
                RsHostEvent::DeleteSurrounding { before, .. } => {
                    // what this reply commits is not in the field yet
                    for _ in 0..before {
                        if self.commit.pop().is_none() {
                            self.delete_before += 1;
                        }
                    }
                }
                RsHostEvent::Key { sym, unicode, up: false, .. } => match sym {
                    KeySyms::BACKSPACE | KeySyms::RETURN => self.handed_back = true,
                    KeySyms::LEFT => self.cursor_back += 1,
                    KeySyms::PAGE_UP | KeySyms::PAGE_DOWN => {}
                    _ => self.commit.extend(char::from_u32(unicode as u32).filter(|c| *c != '\0')),
                },
                RsHostEvent::InputPanel { preedit, aux_up, quick_phrase, code_syllables, syllable_listed, .. } => {
                    self.code_syllables = code_syllables.iter().flat_map(|r| [r.first, r.last]).collect();
                    self.syllable_listed = syllable_listed;
                    self.corrected = corrected(&preedit);
                    self.preedit = text(&preedit);
                    self.preedit_cursor = preedit.cursor;
                    self.aux = text(&aux_up);
                    self.quick_phrase = quick_phrase;
                }
                RsHostEvent::Paged { candidates, cursor_index, lead_in, has_prev, has_next, layout_hint } => {
                    self.list(&candidates);
                    self.has_previous_page = has_prev;
                    self.has_next_page = has_next;
                    (self.total, self.lead, self.lead_in) = (0, cursor_index, lead_in);
                    self.page_cursor = cursor_index;
                    self.vertical = layout_hint == RsLayoutHint::Vertical;
                }
                RsHostEvent::Candidates { total, candidates, predicting, lead, lead_in } => {
                    self.list(&candidates);
                    (self.page_cursor, self.vertical) = (-1, false);
                    self.predicting = predicting;
                    self.total = total;
                    self.lead = lead;
                    self.lead_in = lead_in;
                }
                RsHostEvent::Tip { text } => self.tip = text,
                RsHostEvent::QuickPhraseAdd => self.add_phrase = true,
                RsHostEvent::QuickPhraseUsed { entry, at } => files.phrase_used(entry.into(), at),
                RsHostEvent::ConfChanged { path } => files.conf_changed(host, path)?,
                // the platform keeps its own list of input methods, and asks the toggles and marks where it draws them
                RsHostEvent::ProfileChanged { .. }
                | RsHostEvent::StatusArea { .. }
                | RsHostEvent::PunctuationAsTyped { .. }
                | RsHostEvent::InputMethodChanged { .. }
                | RsHostEvent::SwitchInputMethod { .. }
                | RsHostEvent::ClientPreedit { .. }
                | RsHostEvent::Key { .. } => {}
            }
        }
        failure.map_or(Ok(()), Err)
    }

    fn list(&mut self, candidates: &[RsCandidateEntry]) {
        let page = WordPage::of(candidates);
        (self.hints, self.readings, self.candidates) = (page.hints, page.readings, page.words);
        self.live = page.live;
    }

    /// What stays shown for the next entry: all but what went into the field and was said once.
    pub(crate) fn still_shown(&self) -> Reply {
        Reply {
            commit: String::new(),
            delete_before: 0,
            handed_back: false,
            cursor_back: 0,
            tip: String::new(),
            add_phrase: false,
            ..self.clone()
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_engine_ffi::Utf16;

    // @Uat("PY-183")
    #[test]
    fn the_places_corrected_are_first_and_last_in_utf_16() {
        let c = TextFormatFlag::CORRECTED;
        let piece = |s: &str| Utf16(s.encode_utf16().collect());
        let t = RsFormattedText {
            strings: ["𠮷 ", "hoa", "", " ", "x"].map(piece).to_vec(),
            flags: vec![0, c, c, 0, c],
            cursor: -1,
        };
        assert_eq!(corrected(&t), [3, 5, 7, 7]);
    }
}
