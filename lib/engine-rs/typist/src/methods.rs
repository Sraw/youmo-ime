//! The user's input methods and the one typed with, by the Android host's own rules (`InputContexts`, one context):
//! what 🌐, the picker and a changed list in the settings do. Apart from [Typist](crate::typist::Typist), as it outlives an engine.
use youmo_board::hardware_keys;
use youmo_board::quick_switch::QuickSwitch;
use youmo_engine::runtime::im;
use youmo_host::host_core::HostSetup;
use youmo_host::im_group::ImGroup;
use youmo_host::input_contexts::{InputContexts, SwitchReason};

const CONTEXT: i32 = 0;

pub struct InputMethods {
    contexts: InputContexts,
    listed: Vec<String>,
    available: Vec<String>,
    quick: QuickSwitch,
    /// 中英切换's way back from English.
    chinese: Option<String>,
}

/// What a named switch came to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Named {
    Gone,
    /// Typed with already.
    Here,
    /// Not in the user's list, or of a pack not there: to be said.
    NotAdded,
}

impl Default for InputMethods {
    /// As installed: pinyin, then English.
    fn default() -> Self {
        let listed = vec![im::PINYIN.to_string(), im::ENGLISH.to_string()];
        let mut contexts = InputContexts::new(ImGroup::of("", listed.clone(), im::ENGLISH), 1);
        contexts.activate(CONTEXT);
        let quick = QuickSwitch::restored(None);
        let mut m = InputMethods { contexts, listed, available: HostSetup::available(), quick, chinese: None };
        m.seen();
        m
    }
}

impl InputMethods {
    pub fn current(&self) -> String {
        self.contexts.input_method_of(CONTEXT)
    }

    pub fn enabled(&self) -> &[String] {
        &self.contexts.group.input_methods
    }

    /// The user's list from the settings, in order.
    pub fn set_listed(&mut self, list: Vec<String>) {
        if list != self.listed {
            self.listed = list;
            self.apply();
        }
    }

    /// Those the text pack has the data for ([Typist::methods](crate::typist::Typist::methods)): others are passed over.
    pub fn set_available(&mut self, available: Vec<String>) {
        if available != self.available {
            self.available = available;
            self.apply();
        }
    }

    fn apply(&mut self) {
        let mut list = self.listed.clone();
        if !list.iter().any(|m| self.available.contains(m)) {
            list = vec![im::PINYIN.to_string(), im::ENGLISH.to_string()];
        }
        self.contexts.set_input_methods(&list, &self.available, &mut Vec::new());
        self.seen();
    }

    fn seen(&mut self) {
        let now = self.current();
        self.quick.changed(&now);
        if now != im::ENGLISH {
            self.chinese = Some(now);
        }
    }

    /// The one in use before the current, for the platform to keep across restarts.
    pub fn previous(&self) -> Option<String> {
        self.quick.previous.clone()
    }

    /// What the platform kept; the current one is no previous.
    pub fn restore_previous(&mut self, previous: Option<String>) {
        self.quick.previous = previous.filter(|p| !p.is_empty() && *p != self.current());
        // opened again in English: the installed list's pinyin, seen first, was not the user's
        if self.current() == im::ENGLISH {
            self.chinese = self.quick.previous.clone();
        }
        // the group's default, which Android's profile keeps: what the first goes back to. Gone there and back, as the
        // context's own (an email field's English) would come before it
        let first = self.current();
        if self.enabled().first() == Some(&first) {
            let kept = self.quick.previous.clone().filter(|p| self.enabled().contains(p));
            let to = kept.unwrap_or_else(|| self.contexts.group.default_input_method.clone());
            for name in [to, first] {
                self.contexts.set_current_input_method(Some(CONTEXT), &name, false, &mut Vec::new());
            }
        }
    }

    /// 🌐 at `now_ms` ([QuickSwitch::press]; `quick` the setting): after a pause back to the one used before, pressed
    /// again soon on down the list. False with no other to go to.
    pub fn switch_quick(&mut self, now_ms: i64, quick: bool) -> bool {
        let (current, enabled) = (self.current(), self.enabled().to_vec());
        let Some(to) = self.quick.press(&current, &enabled, now_ms, quick).map(str::to_owned) else { return false };
        // as enumerate: the default from then on
        self.contexts.set_current_input_method(Some(CONTEXT), &to, false, &mut Vec::new());
        self.seen();
        true
    }

    /// Where 🌐 would go now, nothing changed: 选输入法 puts the finger there.
    pub fn quick_target(&self, now_ms: i64, quick: bool) -> Option<String> {
        self.quick.target(&self.current(), self.enabled(), now_ms, quick).map(str::to_owned)
    }

    /// 🌐: the next one, the first after the last. False with no other to go to.
    pub fn switch_next(&mut self) -> bool {
        let moved = self.contexts.enumerate(CONTEXT, true, &mut Vec::new());
        self.seen();
        moved
    }

    /// 中英切换. False with nothing to go to: English, or every Chinese one, not in the list.
    pub fn switch_language(&mut self) -> bool {
        let last = self.chinese.as_deref();
        let Some(to) = hardware_keys::toggle(&self.current(), self.enabled(), last).map(str::to_owned) else {
            return false;
        };
        self.choose(&to);
        true
    }

    /// 长按空格's 在当前输入法和第一个输入法之间切换 (`Instance::toggle`). False with no other to go to.
    pub fn switch_first(&mut self) -> bool {
        let moved = self.contexts.toggle(CONTEXT, SwitchReason::Trigger, &mut Vec::new());
        self.seen();
        moved
    }

    /// A command's switch to `name` ([method](youmo_board::shortcut::KeyCommand::method)).
    pub fn switch_named(&mut self, name: &str) -> Named {
        if !self.enabled().iter().any(|m| m == name) {
            return Named::NotAdded;
        }
        if self.current() == name {
            return Named::Here;
        }
        self.choose(name);
        Named::Gone
    }

    /// The picker's.
    pub fn choose(&mut self, name: &str) {
        self.contexts.set_current_input_method(Some(CONTEXT), name, true, &mut Vec::new());
        self.seen();
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
    }

    // @Uat("KB-510")
    #[test]
    fn a_command_goes_to_each_input_method_there_is() {
        let commands = youmo_board::shortcut::KeyCommand::ALL;
        let named: Vec<&str> = commands.iter().filter_map(|c| c.0.method()).collect();
        assert_eq!(named, HostSetup::available());
        let mut m = InputMethods::default();
        assert_eq!(m.switch_named(im::WUBI), Named::NotAdded);
        assert_eq!(m.current(), im::PINYIN);
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        assert_eq!((m.switch_named(im::WUBI), m.switch_named(im::WUBI)), (Named::Gone, Named::Here));
        m.set_listed(v(&[im::PINYIN, im::ENGLISH]));
        assert_eq!(m.switch_named(im::WUBI), Named::NotAdded, "taken off the list since");
    }

    // @Uat("KB-509")
    #[test]
    fn chinese_and_english_switch_back_to_the_chinese_one_left() {
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        m.choose(im::WUBI);
        assert!(m.switch_language());
        assert_eq!(m.current(), im::ENGLISH);
        assert!(m.switch_language());
        assert_eq!(m.current(), im::WUBI);
        m.set_listed(v(&[im::PINYIN, im::WUBI]));
        assert!(!m.switch_language(), "no English");
        assert_eq!(m.current(), im::WUBI);
        m.set_listed(v(&[im::ENGLISH]));
        assert!(!m.switch_language(), "no Chinese");
    }

    // @Uat("KB-509")
    #[test]
    fn opened_again_chinese_is_the_one_last_used() {
        // as the platforms do at the first field: the list, then what was kept
        let opened = |list: &[&str], previous: &str| {
            let mut m = InputMethods::default();
            m.set_listed(v(list));
            m.restore_previous(Some(previous.into()));
            m
        };
        let mut m = opened(&[im::ENGLISH, im::PINYIN, im::WUBI], im::WUBI);
        assert_eq!(m.current(), im::ENGLISH);
        assert!(m.switch_language());
        assert_eq!(m.current(), im::WUBI);
        // taken off the list since: the first there is
        let mut m = opened(&[im::ENGLISH, im::PINYIN], im::WUBI);
        assert!(m.switch_language());
        assert_eq!(m.current(), im::PINYIN);
    }

    #[test]
    fn the_globe_goes_round_the_users_list() {
        let mut m = InputMethods::default();
        let mut seen = vec![m.current()];
        for _ in 0..2 {
            assert!(m.switch_next());
            seen.push(m.current());
        }
        assert_eq!(seen, [im::PINYIN, im::ENGLISH, im::PINYIN]);
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        assert_eq!(m.current(), im::PINYIN);
        assert!(m.switch_next() && m.switch_next());
        assert_eq!(m.current(), im::WUBI);
        // one added or moved leaves the one typed with
        m.set_listed(v(&[im::ENGLISH, im::WUBI, im::PINYIN]));
        assert_eq!(m.current(), im::WUBI);
        m.set_listed(v(&[im::PINYIN]));
        assert_eq!(m.current(), im::PINYIN);
        assert!(!m.switch_next());
    }

    #[test]
    fn the_globe_after_a_pause_goes_back_to_the_one_used_before() {
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        m.choose(im::WUBI);
        m.choose(im::PINYIN);
        assert_eq!(m.quick_target(0, true).as_deref(), Some(im::WUBI));
        assert!(m.switch_quick(0, true));
        assert_eq!(m.current(), im::WUBI);
        assert!(m.switch_quick(500, true));
        assert_eq!(m.current(), im::ENGLISH, "pressed again soon: on down the list from pinyin, past 五笔");
        assert_eq!(m.previous().as_deref(), Some(im::PINYIN), "where the burst began");
        assert!(m.switch_quick(900, true));
        assert_eq!(m.current(), im::PINYIN, "round at the start");
        assert_eq!(m.previous().as_deref(), Some(im::WUBI), "round where it began: the previous of before");
        assert!(m.switch_quick(9_000, true));
        assert_eq!(m.current(), im::WUBI);
        assert!(m.switch_quick(20_000, false));
        assert_eq!(m.current(), im::PINYIN, "off: the list's next");
    }

    // @Uat("ST-660")
    #[test]
    fn the_first_and_the_one_left_for_it_take_turns() {
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI, im::CANGJIE]));
        let turns = |m: &mut InputMethods| [m.switch_first(), m.switch_first()].map(|moved| (moved, m.current()));
        m.choose(im::WUBI);
        assert!(m.switch_first());
        assert_eq!(m.current(), im::PINYIN);
        assert!(m.switch_first());
        assert_eq!(m.current(), im::WUBI, "not the second of the list");
        // by 🌐 as by the picker
        assert!(m.switch_next());
        assert_eq!((m.current(), turns(&mut m)[1].1.clone()), (im::CANGJIE.into(), im::CANGJIE.into()));
        // opened again
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        m.restore_previous(Some(im::WUBI.into()));
        assert_eq!(m.current(), im::PINYIN);
        assert!(m.switch_first());
        assert_eq!(m.current(), im::WUBI);
        // an email field's English over the first
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        m.choose(im::WUBI);
        m.choose(im::PINYIN);
        let before = m.previous();
        m.choose(im::ENGLISH);
        m.choose(im::PINYIN);
        m.restore_previous(before);
        assert_eq!((m.current(), m.previous()), (im::PINYIN.into(), Some(im::WUBI.into())));
        assert!(m.switch_first());
        assert_eq!(m.current(), im::WUBI, "not the field's English");
        // over another, the one typed with stays
        assert!(m.switch_next() && m.switch_next());
        m.restore_previous(Some(im::WUBI.into()));
        assert_eq!(m.current(), im::ENGLISH);
        m.set_listed(v(&[im::PINYIN]));
        assert!(!m.switch_first());
        assert_eq!(m.current(), im::PINYIN);
    }

    #[test]
    fn a_kept_previous_comes_back_and_one_goes_nowhere() {
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        m.restore_previous(Some(im::WUBI.into()));
        assert!(m.switch_quick(0, true));
        assert_eq!(m.current(), im::WUBI);
        m.restore_previous(Some(im::WUBI.into()));
        assert_eq!(m.previous(), None, "the current one is no previous");
        m.set_listed(v(&[im::PINYIN]));
        assert!(!m.switch_quick(60_000, true));
    }

    #[test]
    fn the_picker_chooses_any_enabled() {
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::PINYIN, im::ENGLISH, im::WUBI]));
        m.choose(im::WUBI);
        assert_eq!(m.current(), im::WUBI);
        m.choose(im::CANGJIE);
        assert_eq!(m.current(), im::WUBI);
        m.choose(im::PINYIN);
        assert_eq!(m.current(), im::PINYIN);
    }

    #[test]
    fn one_without_data_is_passed_over_and_back_with_it() {
        let mut m = InputMethods::default();
        m.set_listed(v(&[im::WUBI, im::ENGLISH]));
        assert_eq!(m.current(), im::WUBI);
        m.set_available(v(&[im::PINYIN, im::ENGLISH]));
        assert_eq!(m.enabled(), [im::ENGLISH]);
        m.set_available(HostSetup::available());
        assert_eq!(m.enabled(), [im::WUBI, im::ENGLISH]);
        // none of the list usable: as installed
        m.set_listed(v(&["gone"]));
        assert_eq!(m.enabled(), [im::PINYIN, im::ENGLISH]);
    }
}
