//! Which keyboard shows and what its keys mean in a field (the board crate's `im_keyboards`, `layout_switch`, `number_pad`,
//! `sticky_numbers`, `multi_tap`, `auto_caps`, `field_track`, `pending_input`, `letter_keys`) and what is asked after a talk
//! (`voice_ask`) for Android, through plain JNI on Kotlin's `KeyPolicyDoor`. Values cross packed in one String each way ([In], [Out]); nothing calls back.

use jni_sys::{JNIEnv, jclass, jdoubleArray, jint, jlong, jobject, jstring};
use std::cell::RefCell;
use std::ffi::c_void;
use youmo_board::auto_caps::{AutoCaps, Caps, NineKeyShift};
use youmo_board::auto_pairs;
use youmo_board::english_field::is_code;
use youmo_board::field::EditorTraits;
use youmo_board::field_track::{Field, FieldTrack};
use youmo_board::handwriting::Writes;
use youmo_board::im_keyboards::{self as im, Chosen, CustomChoice, ImKeyboard};
use youmo_board::layout_switch::{LayoutSwitch, LettersLayout, Target};
use youmo_board::letter_board::{LetterBoard, ones_marks};
use youmo_board::letter_keys::{AddressKeys, semicolon_key, shift_separates};
use youmo_board::multi_tap::MultiTap;
use youmo_board::number_pad::{FieldPad, NumberPad};
use youmo_board::page_stroke::Draws;
use youmo_board::pending_input::{self, Resolution};
use youmo_board::resized::{self, Start};
use youmo_board::space_cursor::LineRush;
use youmo_board::sticky_numbers::StickyNumbers;
use youmo_board::typing::TypingClock;
use youmo_board::voice_ask::{Now, Put, Said, VoiceAsk};

use crate::bar_door;
use crate::board_door::{string, units};
use crate::board_touch_door::{boxed, release};
use crate::floating_door;
use crate::jni_door::method;
use crate::keys_door;
use crate::layouts_door;
use crate::letter_door;
use crate::notice_door;
use crate::panel_door;
use crate::popup_door;
use crate::scene_door;
use crate::swipe_page_door;
use crate::touch_door::{bind, guarded};

/// Kotlin's `Packed`: each value its length (two units, -1 for none) and its text.
pub(crate) struct In<'a>(pub(crate) &'a [u16]);

impl In<'_> {
    pub(crate) fn units(&mut self) -> Option<Vec<u16>> {
        let n = (self.0[0] as i32) << 16 | self.0[1] as i32;
        self.0 = &self.0[2..];
        let (value, rest) = self.0.split_at(usize::try_from(n).ok()?);
        self.0 = rest;
        Some(value.into())
    }

    pub(crate) fn maybe(&mut self) -> Option<String> {
        self.units().map(|t| String::from_utf16_lossy(&t))
    }

    pub(crate) fn text(&mut self) -> String {
        self.maybe().expect("a text")
    }

    pub(crate) fn number(&mut self) -> i64 {
        self.text().parse().expect("a number")
    }

    pub(crate) fn flag(&mut self) -> bool {
        self.number() != 0
    }

    pub(crate) fn many<T>(&mut self, mut read: impl FnMut(&mut Self) -> T) -> Vec<T> {
        (0..self.number()).map(|_| read(self)).collect()
    }

    pub(crate) fn texts(&mut self) -> Vec<String> {
        self.many(Self::text)
    }

    fn keyboard(&mut self) -> ImKeyboard {
        use ImKeyboard::*;
        [Full, Keys18, Keys14, NineKeys, ZhuyinNine, ZhuyinFull, Custom][self.number() as usize]
    }

    pub(crate) fn custom(&mut self) -> Option<CustomChoice> {
        let id = self.maybe()?;
        Some(CustomChoice {
            id,
            name: String::new(),
            family: self.text(),
            based_on: self.maybe(),
            groups: self.texts(),
            drawn: self.flag(),
            table_keys: self.text(),
            stamp: self.text(),
            pads: self.texts(),
        })
    }

    pub(crate) fn customs(&mut self) -> Vec<CustomChoice> {
        self.many(|i| i.custom().expect("a layout"))
    }

    pub(crate) fn chosen(&mut self) -> Chosen {
        Chosen {
            pinyin: self.keyboard(),
            shuangpin: self.keyboard(),
            english: self.keyboard(),
            table: self.keyboard(),
            // one not in it is still on the tables' one
            tables: self.many(|i| (i.text(), i.keyboard())),
            layouts: self.many(|i| (i.text(), i.text())),
            customs: self.texts().into_iter().zip(self.customs()).collect(),
        }
    }

    fn target(&mut self) -> Target {
        match self.number() {
            0 => Target::Keyboard(self.text()),
            1 => Target::Unchanged,
            _ => Target::SymbolPicker,
        }
    }

    fn field(&mut self) -> Field {
        Field {
            package: self.maybe(),
            id: self.number() as i32,
            input_type: self.number() as i32,
            name: self.maybe(),
            hint: self.maybe(),
        }
    }
}

/// [In]'s other way.
#[derive(Default)]
pub(crate) struct Out(pub(crate) Vec<u16>);

impl Out {
    pub(crate) fn units(mut self, text: Option<&[u16]>) -> Self {
        let n = text.map_or(-1, |t| t.len() as i32);
        self.0.extend([(n >> 16) as u16, n as u16]);
        self.0.extend(text.unwrap_or_default());
        self
    }

    pub(crate) fn maybe(self, text: Option<&str>) -> Self {
        self.units(text.map(|t| t.encode_utf16().collect::<Vec<_>>()).as_deref())
    }

    pub(crate) fn text(self, text: &str) -> Self {
        self.maybe(Some(text))
    }

    pub(crate) fn number(self, n: i32) -> Self {
        self.text(&n.to_string())
    }

    pub(crate) fn flag(self, on: bool) -> Self {
        self.number(on as i32)
    }

    pub(crate) fn all<T>(self, values: impl IntoIterator<Item = T>, write: impl Fn(Self, T) -> Self) -> Self {
        values.into_iter().fold(self, write)
    }

    fn slots(self, after: impl IntoIterator<Item = (&'static str, ImKeyboard)>) -> Self {
        self.all(after, |o, (slot, k)| o.text(slot).number(k as i32))
    }

    fn target(self, target: &Target) -> Self {
        match target {
            Target::Keyboard(name) => self.number(0).text(name),
            Target::Unchanged => self.number(1),
            Target::SymbolPicker => self.number(2),
        }
    }
}

// RustImKeyboards' and RustKeyRules' ops
fn answer(op: jint, i: &mut In) -> Out {
    let o = Out::default();
    match op {
        0 => o.all(im::choices(&i.text(), &i.text()), |o, k| o.number(*k as i32)),
        1 => o.flag(im::own_keyboard(&i.text())),
        2 => {
            let (im, scheme, all) = (i.text(), i.text(), i.customs());
            let usable = (0..all.len()).filter(|n| im::usable(&im, &all[*n], &scheme));
            o.all(usable, |o, n| o.number(n as i32))
        }
        3 => o.flag(im::offers(&i.text(), &i.text(), &i.customs())),
        4 | 5 => {
            let (im, chosen, scheme, custom) = (i.text(), i.keyboard(), i.text(), i.custom());
            if op == 4 {
                return o.number(im::effective(&im, chosen, &scheme, custom.as_ref()) as i32);
            }
            match im::fallback(&im, chosen, &scheme, custom.as_ref()) {
                Some(k) => o.number(k as i32),
                None => o.maybe(None),
            }
        }
        6 | 7 => {
            let (chosen, id, scheme, layout) = (i.chosen(), i.text(), i.text(), i.custom());
            match layout {
                Some(layout) if op == 7 => o.slots(im::after_replace(&chosen, &id, &layout, &scheme)),
                layout => o.slots(im::after_delete(&chosen, &id, layout.as_ref(), &scheme)),
            }
        }
        8 => o.all(im::used_by(&i.chosen(), &i.text()), Out::text),
        9 => o.all(im::in_use(&i.chosen(), &i.text()), |o, c| o.text(&c.id)),
        10 => {
            let scheme = i.text();
            let layout = i.custom().expect("a layout");
            o.all(im::SLOTS.into_iter().filter(|im| im::usable(im, &layout, &scheme)), Out::text)
        }
        11 => {
            let (im, scheme) = (i.text(), i.text());
            let typed = im::typed_with(&im, &i.chosen(), &scheme);
            let o = o.number(typed.layout as i32).flag(typed.scheme.is_some()).flag(typed.groups.is_some());
            o.all(typed.groups.unwrap_or_default(), |o, g| o.text(&g))
        }
        12 => {
            let (im, scheme, password, chosen) = (i.text(), i.text(), i.flag(), i.chosen());
            let shown = im::shown(&im, &chosen, &scheme, password);
            o.number(shown.layout as i32).flag(shown.custom.is_some())
        }
        13 => o.flag(im::spells_words(i.flag(), i.flag(), is_code(i.number()))),
        14 => o.number(match pending_input::resolve(&i.text(), i.flag(), i.flag()) {
            Resolution::SelectFirstCandidate => 0,
            Resolution::FinishComposing => 1,
            Resolution::CommitAsTyped => 2,
            Resolution::None => 3,
        }),
        15 => o.flag(pending_input::types_as_is(&i.text(), true, |_| false)),
        16 => o.flag(shift_separates(&i.text(), &i.text(), true, &i.text())),
        17 => o.flag(semicolon_key(&i.text(), &i.text())),
        18 => {
            let traits = EditorTraits { is_uri: i.flag(), is_email: i.flag(), ..EditorTraits::default() };
            o.number(match AddressKeys::of(&traits) {
                AddressKeys::None => 0,
                AddressKeys::Url => 1,
                AddressKeys::Email => 2,
            })
        }
        19 => {
            let text = i.text().encode_utf16().collect::<Vec<_>>();
            o.flag(auto_pairs::types_as_key(&text)).flag(auto_pairs::is_pair(&text))
        }
        20..40 | 550 => keys_door::answer(op, i),
        40..60 => bar_door::answer(op, i),
        60..80 => notice_door::answer(op, i),
        80..100 => popup_door::answer(op, i),
        100..120 => floating_door::answer(op, i),
        120..140 => scene_door::answer(op, i),
        520..530 => crate::board_touch_door::gestures_answer(op, i),
        530..540 => bar_door::zones_answer(op, i),
        // RustVoiceAsk's, off the main thread too: nothing kept is read
        540 => o.flag(Now { on: i.flag(), sensitive: i.flag(), started: false }.asks()),
        541..550 => layouts_door::answer(op, i),
        551 => o.all(ones_marks(&i.text(), &i.texts(), &i.pairs()), |o, m| o.text(&m)),
        1000 => crate::swipe_door::thresholds(i),
        1010..=1018 => swipe_page_door::answer(op, i),
        1019 => swipe_page_door::saved(i, None),
        _ => panel_door::answer(op, i),
    }
}

/// What RustKeyboardSwitch.kt's classes keep here.
enum Kept {
    Letters(LettersLayout),
    Pad(FieldPad),
    Sticky(StickyNumbers),
    Track(FieldTrack),
    Taps(MultiTap),
    Shift(NineKeyShift),
    Caps(AutoCaps),
    Keys(Box<keys_door::Resolver>),
    Rush(LineRush),
    Typing(TypingClock),
    Bar(bar_door::Kept),
    Notice(notice_door::Kept),
    Popup(popup_door::Kept),
    Floating(floating_door::Kept),
    Panel(panel_door::Kept),
    Resize(resized::Kept),
    Ask(VoiceAsk),
    Board(Box<LetterBoard>),
}

impl Kept {
    fn new(kind: jint, i: &mut In) -> Self {
        match kind {
            0 => Self::Letters(LettersLayout::new(LayoutSwitch {
                keyboards: i.texts(),
                text_keyboard: i.text(),
                symbol_picker: i.text(),
            })),
            1 => Self::Pad(FieldPad::default()),
            2 => Self::Sticky(StickyNumbers::default()),
            3 => Self::Track(FieldTrack::default()),
            4 => Self::Taps(MultiTap::new(i.number())),
            5 => Self::Shift(NineKeyShift::default()),
            6 => Self::Caps(AutoCaps::default()),
            7 => Self::Keys(Box::new(keys_door::Resolver::new(i))),
            8 => Self::Rush(LineRush::default()),
            9 => Self::Typing(TypingClock::default()),
            10..30 => Self::Bar(bar_door::Kept::new(kind)),
            30..40 => Self::Notice(notice_door::Kept::new(kind, i)),
            40..50 => Self::Popup(popup_door::Kept::new(kind, i)),
            50..60 => Self::Floating(floating_door::Kept::new(kind, i)),
            70 => Self::Resize(resized::Kept::new(i.number())),
            71 => Self::Ask(VoiceAsk::default()),
            72 => Self::Board(Box::new(letter_door::new(i))),
            _ => Self::Panel(panel_door::Kept::new(kind, i)),
        }
    }

    fn call(&mut self, op: jint, i: &mut In) -> Out {
        let o = Out::default();
        match self {
            Self::Letters(l) if op == 0 => {
                let outcome = l.switch_to(&i.text(), &i.text(), &i.text(), i.flag());
                o.target(&outcome.target).maybe(outcome.remember.as_deref())
            }
            Self::Letters(l) => {
                let shows = l.input_method_changed(&i.text(), &i.text());
                o.text(l.letters()).maybe(shows.as_deref())
            }
            Self::Pad(p) if op == 0 => o.text(p.known(&i.text())),
            Self::Pad(p) => {
                p.field = i.flag().then_some(NumberPad::Full);
                p.numbers = i.custom();
                o.target(&p.shown(i.target(), &i.text()))
            }
            Self::Sticky(s) => {
                let mut kept = false;
                match op {
                    0 => kept = s.field_started(i.flag(), i.flag(), i.field(), i.flag(), i.flag()),
                    1 => s.shown(i.flag(), i.flag()),
                    2 => s.hidden(),
                    _ => s.toggle_lock(),
                }
                o.number(s.mode() as i32).flag(kept)
            }
            Self::Track(t) => o.flag(t.started(i.field(), i.flag(), i.flag())),
            Self::Typing(t) => match op {
                0 => {
                    t.typed(i.flag());
                    o
                }
                1 => {
                    t.letter(i.number());
                    o
                }
                2 => {
                    t.reset();
                    o
                }
                // the keys draw strokes now: the field, input method and keyboard's say, typed or its letter's report to come
                4 => {
                    let composing = t.typing(i.number());
                    let (chosen, password, temp_mode) = (i.flag(), i.flag(), i.flag());
                    let (im, filters) = (i.text(), i.flag());
                    let writes = Writes { im: &im, password, temp_mode, ..Writes::default() };
                    o.flag(Draws { chosen, composing, filters, writes }.keys())
                }
                _ => o.flag(t.typing(i.number())),
            },
            Self::Taps(t) => {
                if op == 2 {
                    t.reset();
                    return o;
                }
                let (key, letters, time) = (i.number() as u16, i.units().unwrap_or_default(), i.number());
                if op == 1 {
                    return o.units(t.peek(key, &letters, time).as_ref().map(std::slice::from_ref));
                }
                // what was typed stays with Kotlin: a mark here tells a run begun anew, which empties it
                t.typed = "typed".into();
                let letter = t.press(key, &letters, time);
                o.flag(t.typed.is_empty()).units(letter.as_ref().map(std::slice::from_ref))
            }
            Self::Shift(s) => {
                let on = i.flag();
                let told = match op {
                    0 => {
                        s.pressed(on);
                        false
                    }
                    1 => s.auto(on),
                    2 => s.typed(),
                    _ => {
                        s.reset();
                        false
                    }
                };
                o.number(s.caps() as i32).flag(told)
            }
            Self::Caps(c) if op == 0 => {
                let current = [Caps::None, Caps::Once, Caps::Lock][i.number() as usize];
                o.number(c.next(current, i.flag()) as i32)
            }
            Self::Caps(c) => {
                c.changed();
                o
            }
            Self::Keys(k) => k.call(op, i),
            Self::Rush(r) => keys_door::rushed(r, op, i),
            Self::Bar(_) => o,
            Self::Notice(n) => n.call(op, i),
            Self::Popup(p) => p.call(op, i),
            Self::Floating(f) => f.call(),
            Self::Panel(p) => p.call(op, i),
            Self::Board(b) => letter_door::call(b, op, i),
            // RustVoiceAsk's
            Self::Ask(a) => match op {
                0 => o.units(a.ended().as_deref()),
                1 => o.units(a.landed(i.number() as i32, i.flag()).as_deref()),
                _ => o.number(match a.put_in(&i.units().unwrap_or_default()) {
                    Put::Nothing => 0,
                    Put::Report => 1,
                    Put::End => 2,
                }),
            },
            // RustResizeKept's
            Self::Resize(k) => match op {
                0 => {
                    k.resized(i.maybe(), i.flag(), i.number());
                    o
                }
                1 => o.flag(k.finishing(i.number())),
                _ => {
                    let field = i.maybe();
                    o.number(match k.started(field.as_deref(), i.number()) {
                        Start::None => 0,
                        Start::Keep => 1,
                        Start::Drop => 2,
                    })
                }
            },
        }
    }
}

// RustVoiceAsk's calls in numbers alone
fn asked(ask: &mut VoiceAsk, op: jint, a: i64, b: i64) -> i64 {
    let bit = |n: u32| b >> n & 1 == 1;
    let now = Now { on: bit(0), sensitive: bit(1), started: bit(2) };
    let said = |s: Option<Said>| s.map_or(-1, |s| s as i64);
    match op {
        0 => ask.began(),
        1 => return ask.posting().into(),
        2 => return ask.talk().into(),
        3 => ask.voicing(b != 0, a as i32),
        4 => return ask.told(now).into(),
        5 => return ask.window().into(),
        6 => return ask.replied(a as i32, bit(3), bit(4), now).into(),
        7 => return said(ask.says(a as i32, bit(3), bit(4), bit(5), now)),
        8 => return said(Some(Said::after(a != 0, b != 0))),
        _ => ask.reset(),
    }
    0
}

/// # Safety
/// [env] the calling thread's, [values] a live String.
unsafe extern "system" fn ask(env: *mut JNIEnv, _: jclass, op: jint, values: jstring) -> jstring {
    // SAFETY: as above
    unsafe {
        let values = units(env, values);
        string(env, guarded(env, None, || Some(answer(op, &mut In(&values)).0)).as_deref())
    }
}

/// # Safety
/// As [ask].
unsafe extern "system" fn make(env: *mut JNIEnv, _: jclass, kind: jint, values: jstring) -> jlong {
    crate::error::hook_panics();
    // SAFETY: as above
    unsafe {
        let values = units(env, values);
        guarded(env, 0, || boxed(RefCell::new(Kept::new(kind, &mut In(&values)))))
    }
}

/// # Safety
/// As [ask]; [handle] [make]'s, which Kotlin releases once its object is no more; main thread only.
unsafe extern "system" fn call(env: *mut JNIEnv, _: jobject, handle: jlong, op: jint, values: jstring) -> jstring {
    // SAFETY: as above
    unsafe {
        let (kept, values) = (&*(handle as usize as *const RefCell<Kept>), units(env, values));
        string(env, guarded(env, None, || Some(kept.borrow_mut().call(op, &mut In(&values)).0)).as_deref())
    }
}

/// What crosses in numbers alone.
///
/// # Safety
/// As [call].
unsafe extern "system" fn tell(
    env: *mut JNIEnv,
    _: jobject,
    handle: jlong,
    op: jint,
    a: jlong,
    b: jlong,
    c: jlong,
) -> jlong {
    // SAFETY: as above
    unsafe {
        let kept = &*(handle as usize as *const RefCell<Kept>);
        guarded(env, 0, || match &mut *kept.borrow_mut() {
            Kept::Bar(bar) => bar.tell(op, a, b),
            Kept::Notice(notice) => notice.tell(op, a, b),
            Kept::Popup(popup) => popup.tell(op, a),
            Kept::Floating(floating) => floating.tell(op, a, b, c),
            Kept::Ask(ask) => asked(ask, op, a, b),
            _ => 0,
        })
    }
}

/// [notice_door::figure] of a policy kept.
///
/// # Safety
/// As [call] and [notice_door::figured].
unsafe extern "system" fn work(env: *mut JNIEnv, _: jobject, handle: jlong, op: jint, values: jdoubleArray) {
    // SAFETY: as above
    unsafe {
        let kept = &*(handle as usize as *const RefCell<Kept>);
        notice_door::figured(env, values, |f| match &mut *kept.borrow_mut() {
            Kept::Floating(floating) => floating.work(op, f),
            _ => [0.0; 6],
        })
    }
}

/// # Safety
/// As [crate::touch_door::register].
pub(crate) unsafe fn register(env: *mut JNIEnv) -> bool {
    let door = [
        method(b"ask\0", b"(ILjava/lang/String;)Ljava/lang/String;\0", ask as *mut c_void),
        method(b"make\0", b"(ILjava/lang/String;)J\0", make as *mut c_void),
        method(b"figure\0", b"(I[D)V\0", notice_door::figure as *mut c_void),
        method(b"release\0", b"(J)V\0", release::<RefCell<Kept>> as *mut c_void),
    ];
    let kept = [
        method(b"call\0", b"(JILjava/lang/String;)Ljava/lang/String;\0", call as *mut c_void),
        method(b"tell\0", b"(JIJJJ)J\0", tell as *mut c_void),
        method(b"work\0", b"(JI[D)V\0", work as *mut c_void),
    ];
    // SAFETY: as above
    unsafe {
        bind(env, c"org/fcitx/fcitx5/android/engine/rs/KeyPolicyDoor", &door).is_some()
            && bind(env, c"org/fcitx/fcitx5/android/engine/rs/KeyPolicyDoor$Kept", &kept).is_some()
    }
}
