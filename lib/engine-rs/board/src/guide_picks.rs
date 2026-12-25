//! The guide's 选中文输入法 (Kotlin: ime-core's `ImPicks`) and whom its feature pages are for (`GuideFeature`).

use crate::im_keyboards::{Chosen, ImKeyboard, Layout, choices, shown};
use youmo_engine::runtime::im;

/// The page's rows: the Chinese input methods, as the input method list orders them.
pub const LISTED: [&str; 8] =
    [im::PINYIN, im::SHUANGPIN, im::WUBI, im::CANGJIE, im::ZIRANMA, im::ERBI, im::WUBI_PINYIN, im::STROKE];

/// `GuideFeature` but `EVERYONE`: 笔画筛选; 拆字 in pinyin typed letter by letter; in pinyin on grouped keys, the key
/// list's U; in 双拼, on every keyboard of its.
pub const FEATURES: [&str; 4] = ["STROKE_FILTER", "PINYIN_CHAIZI", "PINYIN_CHAIZI_KEYS", "SHUANGPIN_CHAIZI"];

/// Those of [FEATURES] a user of [ims] has, pinyin on [pinyin]: one input method that has it is enough.
pub fn features(ims: &[String], pinyin: Layout) -> Vec<&'static str> {
    let uses = |im: &str| ims.iter().any(|i| i == im);
    let grouped = matches!(pinyin, Layout::PinyinNine | Layout::Pinyin14 | Layout::Pinyin18);
    let has = [
        ims.iter().any(|i| im::filters_by_strokes(i)),
        uses(im::PINYIN) && pinyin == Layout::Text,
        uses(im::PINYIN) && grouped,
        uses(im::SHUANGPIN),
    ];
    FEATURES.into_iter().zip(has).filter(|f| f.1).map(|f| f.0).collect()
}

/// As its setting stores it; one not known is the full keyboard.
pub fn keyboard_named(name: &str) -> ImKeyboard {
    let all = keyboards().iter().copied().chain([ImKeyboard::Custom]);
    all.into_iter().find(|k| format!("{k:?}") == name).unwrap_or_default()
}

/// By its name, as the platforms pass [`shown`]'s on; one not known is the letters'.
pub fn layout_named(name: &str) -> Layout {
    Layout::ALL.into_iter().find(|l| format!("{l:?}") == name).unwrap_or(Layout::Text)
}

/// [ims] ticked in the order ticked, pinyin's [keyboard], 双拼's [scheme] as its setting stores it. Also what the user
/// has now, [ims] then every input method enabled.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Picks {
    pub ims: Vec<String>,
    pub keyboard: ImKeyboard,
    pub scheme: String,
}

/// What to write; None for each left as it was.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Change {
    pub enabled: Option<Vec<String>>,
    pub keyboard: Option<ImKeyboard>,
    pub scheme: Option<String>,
}

/// Pinyin's keyboards offered: the app's own, never a layout of the user's.
pub fn keyboards() -> &'static [ImKeyboard] {
    choices(im::PINYIN, "")
}

impl Picks {
    /// The ticks as the page opens, [now] being what the user has.
    pub fn of(now: &Picks) -> Picks {
        let ims = now.ims.iter().filter(|i| LISTED.contains(&i.as_str())).cloned().collect();
        Picks { ims, ..now.clone() }
    }

    fn ticked(&self, im: &str) -> bool {
        self.ims.iter().any(|i| i == im)
    }

    /// Ticked last, or taken off with the later ones moved up: an input method's number is its place in [Picks::ims].
    pub fn toggle(mut self, im: &str) -> Picks {
        if self.ticked(im) {
            self.ims.retain(|i| i != im);
        } else {
            self.ims.push(im.into());
        }
        self
    }

    /// Whom the guide's feature pages are for: as ticked; none ticked keeps [now]'s, as nothing is written then.
    /// [layout]: pinyin's now.
    pub fn features(&self, now: &Picks, layout: Layout) -> Vec<&'static str> {
        if self.ims.is_empty() {
            return features(&now.ims, layout);
        }
        let layout = if self.keyboard == ImKeyboard::Custom {
            layout
        } else {
            shown(im::PINYIN, &Chosen { pinyin: self.keyboard, ..Chosen::default() }, "", false).layout
        };
        features(&self.ims, layout)
    }

    /// None with nothing to write: none ticked, or nothing changed. A list changed is the ticked in their order, then
    /// those this page does not list as they were (English, one added meanwhile); a keyboard or scheme only for one
    /// ticked.
    pub fn after(&self, now: &Picks) -> Option<Change> {
        if self.ims.is_empty() {
            return None;
        }
        // ticks as they were leave the list alone, English first included
        let enabled = (self.ims != Picks::of(now).ims).then(|| {
            let kept = now.ims.iter().filter(|i| !LISTED.contains(&i.as_str()));
            self.ims.iter().chain(kept).cloned().collect::<Vec<_>>()
        });
        let change = Change {
            enabled: enabled.filter(|e| *e != now.ims),
            keyboard: Some(self.keyboard).filter(|k| self.ticked(im::PINYIN) && *k != now.keyboard),
            scheme: Some(self.scheme.clone()).filter(|s| self.ticked(im::SHUANGPIN) && *s != now.scheme),
        };
        Some(change).filter(|c| *c != Change::default())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::im_keyboards::CustomChoice;

    const FILTER: &str = FEATURES[0];
    const LETTERS: &str = FEATURES[1];
    const KEYS: &str = FEATURES[2];
    const SHUANGPIN: &str = FEATURES[3];

    fn list(ims: &[&str]) -> Vec<String> {
        ims.iter().map(|i| i.to_string()).collect()
    }

    fn picks(ims: &[&str], keyboard: ImKeyboard, scheme: &str) -> Picks {
        Picks { ims: list(ims), keyboard, scheme: scheme.into() }
    }

    fn fresh() -> Picks {
        picks(&[im::PINYIN, im::ENGLISH], ImKeyboard::Full, "Xiaohe")
    }

    fn on(keyboard: ImKeyboard, family: &str, based_on: Option<&str>) -> Layout {
        let custom = CustomChoice {
            id: "mine".into(),
            name: "Mine".into(),
            family: family.into(),
            based_on: based_on.map(Into::into),
            groups: Vec::new(),
            drawn: true,
            table_keys: String::new(),
            stamp: String::new(),
            pads: Vec::new(),
        };
        let mut chosen = Chosen { pinyin: keyboard, ..Chosen::default() };
        chosen.layouts.push((im::PINYIN.into(), "mine".into()));
        chosen.customs.push(("mine".into(), custom));
        shown(im::PINYIN, &chosen, "", false).layout
    }

    #[test]
    fn stroke_filter_is_every_chinese_input_methods_but_strokes() {
        for name in LISTED {
            let has = features(&list(&[name]), Layout::Text).contains(&FILTER);
            assert_eq!(has, name != im::STROKE, "{name}");
        }
        assert_eq!(features(&list(&[im::ENGLISH]), Layout::Text), [""; 0]);
    }

    #[test]
    fn pinyins_chaizi_is_by_its_keyboard() {
        let of = |layout| features(&list(&[im::PINYIN]), layout);
        for (keyboard, chaizi) in [
            (ImKeyboard::Full, Some(LETTERS)),
            (ImKeyboard::NineKeys, Some(KEYS)),
            (ImKeyboard::Keys14, Some(KEYS)),
            (ImKeyboard::Keys18, Some(KEYS)),
            // typed in its own codes, no u
            (ImKeyboard::ZhuyinNine, None),
            (ImKeyboard::ZhuyinFull, None),
        ] {
            let expected: Vec<_> = [FILTER].into_iter().chain(chaizi).collect();
            assert_eq!(of(on(keyboard, "letters", None)), expected, "{keyboard:?}");
        }
        assert_eq!(of(on(ImKeyboard::Custom, "letters", None)), [FILTER, LETTERS]);
        assert_eq!(of(on(ImKeyboard::Custom, "nine", Some("nine"))), [FILTER, KEYS]);
        assert_eq!(of(on(ImKeyboard::Custom, "grouped", Some("k14"))), [FILTER, KEYS]);
    }

    #[test]
    fn one_input_method_in_use_that_has_it_is_enough() {
        assert_eq!(features(&list(&[im::WUBI, im::ENGLISH]), Layout::Text), [FILTER]);
        assert_eq!(features(&list(&[im::WUBI, im::SHUANGPIN]), Layout::Text), [FILTER, SHUANGPIN]);
        assert_eq!(features(&list(&[im::CANGJIE, im::PINYIN]), Layout::PinyinNine), [FILTER, KEYS]);
        assert_eq!(features(&[], Layout::Text), [""; 0]);
    }

    #[test]
    fn the_keyboards_in_their_order() {
        use ImKeyboard::*;
        assert_eq!(keyboards(), [Full, Keys18, Keys14, NineKeys, ZhuyinNine, ZhuyinFull]);
    }

    #[test]
    fn names_are_those_stored() {
        for k in keyboards().iter().copied().chain([ImKeyboard::Custom]) {
            assert_eq!(keyboard_named(&format!("{k:?}")), k);
        }
        assert_eq!(keyboard_named("Gone"), ImKeyboard::Full);
        assert_eq!(layout_named("PinyinNine"), Layout::PinyinNine);
        assert_eq!(layout_named(""), Layout::Text);
    }

    #[test]
    fn taken_as_they_are_nothing_is_written() {
        assert_eq!(Picks::of(&fresh()).ims, [im::PINYIN]);
        assert_eq!(Picks::of(&fresh()).after(&fresh()), None);
        let custom = picks(&[im::ENGLISH, im::WUBI, im::PINYIN], ImKeyboard::Custom, "MS");
        let as_is = Picks::of(&custom);
        assert_eq!(as_is.ims, [im::WUBI, im::PINYIN]);
        assert_eq!(as_is.after(&custom), None, "English first stays first");
        assert_eq!(as_is.clone().toggle(im::PINYIN).toggle(im::PINYIN).after(&custom), None);
        // ticked again after: an order of the user's, English after the ticked
        let moved = as_is.toggle(im::WUBI).toggle(im::WUBI).after(&custom).unwrap();
        assert_eq!(moved.enabled.unwrap(), [im::PINYIN, im::WUBI, im::ENGLISH]);
    }

    #[test]
    fn numbered_in_the_order_ticked_and_moved_up_when_one_is_taken_off() {
        let three = picks(&[], ImKeyboard::Full, "Xiaohe").toggle(im::SHUANGPIN).toggle(im::WUBI).toggle(im::STROKE);
        assert_eq!(three.ims, [im::SHUANGPIN, im::WUBI, im::STROKE]);
        let less = three.toggle(im::WUBI);
        assert_eq!(less.after(&fresh()).unwrap().enabled.unwrap(), [im::SHUANGPIN, im::STROKE, im::ENGLISH]);
    }

    #[test]
    fn none_ticked_changes_nothing() {
        let none = Picks { keyboard: ImKeyboard::NineKeys, ..Picks::of(&fresh()).toggle(im::PINYIN) };
        assert_eq!(none.after(&fresh()), None);
    }

    #[test]
    fn those_this_page_does_not_list_stay_in_their_order_after() {
        let now = picks(&[im::ENGLISH, im::PINYIN, "keyboard-other", im::WUBI], ImKeyboard::Full, "Xiaohe");
        let change = Picks::of(&now).toggle(im::SHUANGPIN).after(&now).unwrap();
        assert_eq!(change.enabled.unwrap(), [im::PINYIN, im::WUBI, im::SHUANGPIN, im::ENGLISH, "keyboard-other"]);
    }

    #[test]
    fn a_keyboard_or_scheme_is_written_only_for_one_ticked_and_changed() {
        let keyboard = Picks { keyboard: ImKeyboard::NineKeys, ..Picks::of(&fresh()) };
        let nine = Change { keyboard: Some(ImKeyboard::NineKeys), ..Change::default() };
        assert_eq!(keyboard.after(&fresh()), Some(nine));
        let now = picks(&[im::SHUANGPIN, im::ENGLISH], ImKeyboard::Full, "Xiaohe");
        let scheme = Picks { scheme: "MS".into(), ..Picks::of(&now) };
        assert_eq!(scheme.after(&now), Some(Change { scheme: Some("MS".into()), ..Change::default() }));
        // pinyin's keyboard changed, then pinyin taken off for 五笔
        let other = Picks { keyboard: ImKeyboard::NineKeys, scheme: "MS".into(), ..Picks::of(&fresh()) };
        let change = other.toggle(im::PINYIN).toggle(im::WUBI).after(&fresh()).unwrap();
        assert_eq!(change, Change { enabled: Some(list(&[im::WUBI, im::ENGLISH])), ..Change::default() });
    }

    #[test]
    fn the_feature_pages_are_for_what_is_ticked_or_with_none_for_what_is_kept() {
        let now = fresh();
        let sp = Picks::of(&now).toggle(im::PINYIN).toggle(im::SHUANGPIN);
        assert_eq!(sp.features(&now, Layout::Text), [FILTER, SHUANGPIN]);
        let nine = Picks { keyboard: ImKeyboard::NineKeys, ..Picks::of(&now) };
        assert_eq!(nine.features(&now, Layout::Text), [FILTER, KEYS]);
        // none ticked: nothing is written, so the keyboard and the list kept
        assert_eq!(nine.toggle(im::PINYIN).features(&now, Layout::Text), [FILTER, LETTERS]);
        // a layout of the user's kept, not chosen anew
        let custom = Picks { keyboard: ImKeyboard::Custom, ..now };
        assert_eq!(Picks::of(&custom).features(&custom, Layout::PinyinNine), [FILTER, KEYS]);
    }
}
