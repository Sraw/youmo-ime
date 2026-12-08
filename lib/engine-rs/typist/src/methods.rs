//! The user's input methods and the one typed with, by the Android host's own rules (`InputContexts`, one context):
//! what 🌐, the picker and a changed list in the settings do. Apart from [Typist](crate::typist::Typist), as it outlives an engine.
use youmo_engine::runtime::im;
use youmo_host::host_core::HostSetup;
use youmo_host::im_group::ImGroup;
use youmo_host::input_contexts::InputContexts;

const CONTEXT: i32 = 0;

pub struct InputMethods {
    contexts: InputContexts,
    listed: Vec<String>,
    available: Vec<String>,
}

impl Default for InputMethods {
    /// As installed: pinyin, then English.
    fn default() -> Self {
        let listed = vec![im::PINYIN.to_string(), im::ENGLISH.to_string()];
        let mut contexts = InputContexts::new(ImGroup::of("", listed.clone(), im::ENGLISH), 1);
        contexts.activate(CONTEXT);
        InputMethods { contexts, listed, available: HostSetup::available() }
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
    }

    /// 🌐: the next one, the first after the last. False with no other to go to.
    pub fn switch_next(&mut self) -> bool {
        self.contexts.enumerate(CONTEXT, true, &mut Vec::new())
    }

    /// The picker's.
    pub fn choose(&mut self, name: &str) {
        self.contexts.set_current_input_method(Some(CONTEXT), name, true, &mut Vec::new());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn v(s: &[&str]) -> Vec<String> {
        s.iter().map(|s| s.to_string()).collect()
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
