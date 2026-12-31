//! What IBus asks of an engine told to the door, and what is to be on show after it. No D-Bus here.
//!
//! IBus and the desktops put a composition into the text themselves where its field is left, a click ends it or another
//! input method is chosen, as [Say::Composition] asks them to. By the time that is heard here another field may have the
//! focus, a password's too: nothing is ever committed on it.

use std::collections::HashMap;
use youmo_door::door::{self, Door};
use youmo_door::doors::Doors;
use youmo_door::programs;
use youmo_wire::link::Ports;
use youmo_wire::message::{Field, MenuLine, Program, Shown, TELLS_MS};

/// The line of the menu whose sign GNOME and IBus's own panel have for the input method.
pub const MODE: &str = "InputMode";

const RELEASED: u32 = 1 << 30;
const SURROUNDING: u32 = 1 << 5;

const LEFT: (u32, u32) = (0xff51, 105);
const UP: (u32, u32) = (0xff52, 103);
const DOWN: (u32, u32) = (0xff54, 108);

// X11 counts the kernel's codes, which IBus has, from 8
const FIRST: u32 = 8;

// the menu's lines, where no engine answered: how often and how long they are asked for again
const ASK_AGAIN_MS: u64 = 500;
const ASKED_MOST: u32 = 20;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Say {
    Commit(String),
    /// Empty: none. The cursor in characters.
    Composition(String, u32),
    Above(String),
    List(Option<List>),
    Menu {
        chinese: bool,
        lines: Vec<MenuLine>,
    },
    /// A key pressed and let go in the program: its sym and the kernel's code.
    Key(u32, u32),
}

/// One page, as the engine has it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct List {
    pub labels: Vec<String>,
    pub words: Vec<String>,
    pub highlighted: Option<u32>,
    pub previous: bool,
    pub next: bool,
    pub vertical: bool,
}

/// One of IBus's engines, by the number its path ends in. What a field is stays with it: IBus says nothing where the
/// next one is the same.
#[derive(Default)]
struct Engine {
    purpose: u32,
    hints: u32,
    caps: u32,
}

struct Place {
    engine: u32,
    context: u32,
    client: String,
}

// as last told
#[derive(Default)]
struct OnShow {
    composition: (String, u32),
    above: String,
    list: Option<List>,
    page: u32,
}

#[derive(Default)]
struct Menu {
    lines: Vec<MenuLine>,
    chinese: bool,
    known: bool,
    asked: u32,
}

pub struct Shell<P: Ports> {
    doors: Doors<P>,
    now_ms: Box<dyn Fn() -> u64>,
    engines: HashMap<u32, Engine>,
    // the one the panel shows, though no field may be typed in
    current: Option<u32>,
    at: Option<Place>,
    // the field changed, or what it is, and the door does not know it yet
    untold: bool,
    arrived: bool,
    on: OnShow,
    menu: Menu,
    ask_at: Option<u64>,
    // when the notice goes that alone is on show
    gone_at: Option<u64>,
    tip: String,
    // the key held, of a program that tells of keys let go
    held: Option<u32>,
    lets_go: bool,
    says: Vec<(u32, Say)>,
}

impl<P: Ports> Shell<P> {
    pub fn new(doors: Doors<P>, now_ms: impl Fn() -> u64 + 'static) -> Shell<P> {
        Shell {
            doors,
            now_ms: Box::new(now_ms),
            engines: HashMap::new(),
            current: None,
            at: None,
            untold: false,
            arrived: false,
            on: OnShow::default(),
            menu: Menu { chinese: true, ..Menu::default() },
            ask_at: None,
            gone_at: None,
            tip: String::new(),
            held: None,
            lets_go: false,
            says: Vec::new(),
        }
    }

    pub fn composing(&self) -> bool {
        !self.on.composition.0.is_empty()
    }

    /// What is to be said since the last time, and by which engine.
    pub fn says(&mut self) -> Vec<(u32, Say)> {
        std::mem::take(&mut self.says)
    }

    fn say(&mut self, say: Say) {
        self.says.extend(self.current.map(|engine| (engine, say)));
    }

    pub fn made(&mut self, engine: u32) {
        self.engines.insert(engine, Engine::default());
    }

    pub fn destroyed(&mut self, engine: u32) {
        self.focus_out(engine);
        self.engines.remove(&engine);
    }

    /// `client`: the program or what stands for it. IBus has one named `fake` where the user is in no field.
    pub fn focus_in(&mut self, engine: u32, path: &str, client: &str) {
        let number = path.rsplit(|c: char| !c.is_ascii_digit()).next().and_then(|n| n.parse().ok());
        let context = number.unwrap_or(1);
        let same = |at: &Place| at.engine == engine && at.context == context && at.client == client;
        if self.at.as_ref().is_some_and(same) {
            return;
        }
        if self.at.as_ref().is_some_and(|at| (at.engine, at.context) != (engine, context)) || client == "fake" {
            self.left();
        }
        self.current = Some(engine);
        (self.on, self.gone_at, self.held, self.lets_go) = (OnShow::default(), None, None, false);
        self.at = (client != "fake").then(|| Place { engine, context, client: client.to_owned() });
        (self.untold, self.arrived) = (self.at.is_some(), true);
    }

    pub fn focus_out(&mut self, engine: u32) {
        if self.current == Some(engine) {
            self.left();
            self.current = None;
        }
    }

    fn left(&mut self) {
        if let Some(at) = self.at.take() {
            self.doors.left(at.context);
        }
        (self.on, self.ask_at, self.gone_at) = (OnShow::default(), None, None);
    }

    /// What the field is. The door is told with the next key: GNOME says it is an ordinary one just before it is left.
    pub fn kind(&mut self, engine: u32, purpose: u32, hints: u32) {
        let known = self.engines.entry(engine).or_default();
        (known.purpose, known.hints) = (purpose, hints);
        if self.at.as_ref().is_some_and(|at| at.engine == engine) {
            self.untold = true;
            if is_secret(purpose, hints) {
                // with no key: IBus would put the letters in as the field is left
                self.here(engine);
            }
        }
    }

    pub fn can(&mut self, engine: u32, caps: u32) {
        self.engines.entry(engine).or_default().caps = caps;
    }

    // the field typed in, where it is this one's, which the door knows after it
    fn here(&mut self, engine: u32) -> Option<u32> {
        let at = self.at.as_ref().filter(|at| at.engine == engine)?;
        let context = at.context;
        if std::mem::take(&mut self.untold) {
            let known = self.engines.entry(engine).or_default();
            let field = field(known.purpose, known.hints, &at.client);
            if self.doors.focus(context, field) {
                // it may be a password's by now
                self.put_away(false);
            }
        }
        Some(context)
    }

    /// The program's text; the cursor and the other end of what is selected in characters.
    pub fn before(&mut self, engine: u32, text: &str, cursor: u32, anchor: u32) {
        let tells = self.engines.get(&engine).is_some_and(|e| e.caps & SURROUNDING != 0);
        if let Some(context) = self.here(engine).filter(|_| tells) {
            let text = door::last(text, cursor.min(anchor) as usize);
            self.doors.with((), |d| d.before(context, text));
        }
    }

    /// The program ended the composition, and has its letters.
    pub fn reset(&mut self, engine: u32) {
        if let Some(at) = self.at.as_ref().filter(|at| at.engine == engine) {
            let context = at.context;
            self.doors.with((), |d| d.reset(context));
            self.on.composition = Default::default();
            self.put_away(false);
        }
    }

    /// Whether the program does not get it.
    pub fn key(&mut self, engine: u32, sym: u32, code: u32, state: u32) -> bool {
        let up = state & RELEASED != 0;
        let repeat = self.repeats(code, up);
        self.typed(engine, sym, code, state, repeat)
    }

    fn typed(&mut self, engine: u32, sym: u32, code: u32, state: u32, repeat: bool) -> bool {
        let Some(context) = self.here(engine) else { return false };
        let up = state & RELEASED != 0;
        let of_x11 = if code == 0 { 0 } else { code.saturating_add(FIRST) };
        let now = (self.now_ms)();
        let key = door::key(sym as i32, (state & !RELEASED) as i32, of_x11, 0, now, up, repeat);
        if let Some(shown) = self.doors.with(None, |d| d.key(context, key)) {
            let taken = shown.taken;
            self.show(shown);
            return taken;
        }
        if up && self.on.composition.0.is_empty() {
            // what its press had to say stays to be read
            return false;
        }
        self.put_away(true);
        if !up && let Some(why) = self.doors.trouble(now) {
            self.above(why.to_owned());
            self.gone_at = Some(now + TELLS_MS as u64);
        }
        false
    }

    // IBus does not tell. A program that never tells of a key let go has none that repeats.
    fn repeats(&mut self, code: u32, up: bool) -> bool {
        self.lets_go |= up;
        if up {
            self.held.take_if(|held| *held == code);
            return false;
        }
        let before = self.held.replace(code);
        self.lets_go && code != 0 && before == Some(code)
    }

    pub fn click(&mut self, engine: u32, index: u32, button: u32) {
        // IBus has no menu for a candidate
        if button <= 1 {
            let page = self.on.page;
            self.after(engine, |d, context| d.pick(context, page, index));
        }
    }

    pub fn turn(&mut self, engine: u32, next: bool) {
        let page = self.on.page;
        self.after(engine, |d, context| d.turn(context, page, next));
    }

    /// The wheel over the candidates.
    pub fn wheel(&mut self, engine: u32, down: bool) {
        if self.on.list.is_some() {
            let (sym, code) = if down { DOWN } else { UP };
            // no key of the user's, by which repeats are told
            self.typed(engine, sym, code, 0, false);
            self.typed(engine, sym, code, RELEASED, false);
        }
    }

    fn after(&mut self, engine: u32, does: impl FnOnce(&mut Door<P>, u32) -> Option<Shown>) {
        if let Some(context) = self.here(engine) {
            match self.doors.with(None, |d| does(d, context)) {
                Some(shown) => self.show(shown),
                None => self.put_away(true),
            }
        }
    }

    /// A line of the menu. GNOME takes the focus off the field while its menu is open.
    pub fn menu_pick(&mut self, engine: u32, id: &str) {
        let context = self.here(engine);
        let chinese = self.menu.chinese;
        let shown =
            self.doors.with(None, |d| if id == MODE { d.turn_to(context, !chinese) } else { d.menu_pick(context, id) });
        match shown {
            _ if context.is_none() => {}
            Some(shown) => self.show(shown),
            None => self.put_away(true),
        }
        if self.current == Some(engine) {
            self.tell_menu(false);
        }
    }

    fn show(&mut self, shown: Shown) {
        if !shown.commit.is_empty() {
            self.say(Say::Commit(shown.commit.clone()));
        }
        let cursor = characters(&shown.preedit, shown.preedit_cursor);
        let now = (self.now_ms)();
        self.gone_at = door::tells(&shown).then(|| now + TELLS_MS as u64);
        // a notice stays over several keys
        let turned = !shown.tip.is_empty() && shown.tip != self.tip;
        self.tip.clone_from(&shown.tip);
        let above = door::above(&shown);
        let of = |c: &youmo_wire::message::Candidate| {
            [&*c.text, &door::beside(c)].into_iter().filter(|t| !t.is_empty()).collect::<Vec<_>>().join(" ")
        };
        let list = (!shown.candidates.is_empty()).then(|| List {
            labels: shown.candidates.iter().map(|c| c.label.clone()).collect(),
            words: shown.candidates.iter().map(of).collect(),
            highlighted: shown.highlighted,
            previous: shown.has_previous,
            next: shown.has_next,
            vertical: shown.vertical,
        });
        self.on.page = shown.page;
        self.composition(shown.preedit, cursor);
        // a program may end a composition that is still there on an arrow
        (0..shown.cursor_back).for_each(|_| self.say(Say::Key(LEFT.0, LEFT.1)));
        self.above(above);
        self.list(list);
        if shown.chinese != self.menu.chinese || turned || !self.menu.known {
            self.tell_menu(false);
        }
    }

    fn composition(&mut self, text: String, cursor: u32) {
        if self.on.composition != (text.clone(), cursor) {
            self.on.composition = (text.clone(), cursor);
            self.say(Say::Composition(text, cursor));
        }
    }

    fn above(&mut self, text: String) {
        if self.on.above != text {
            self.on.above.clone_from(&text);
            self.say(Say::Above(text));
        }
    }

    fn list(&mut self, list: Option<List>) {
        if self.on.list != list {
            self.on.list.clone_from(&list);
            self.say(Say::List(list));
        }
    }

    // takes what is on show off the field; with `keep` the letters go in
    fn put_away(&mut self, keep: bool) {
        self.gone_at = None;
        let letters = self.on.composition.0.replace(' ', "");
        if keep && !letters.is_empty() {
            self.say(Say::Commit(letters));
        }
        self.composition(String::new(), 0);
        self.above(String::new());
        self.list(None);
    }

    // `again`: by the clock
    fn tell_menu(&mut self, again: bool) {
        let lines = self.doors.with(None, |d| d.menu(again));
        self.menu.chinese = self.doors.with(true, |d| d.chinese());
        self.menu.known = lines.is_some();
        self.ask_at = None;
        if let Some(lines) = lines {
            (self.menu.lines, self.menu.asked) = (lines, 0);
        } else if self.menu.asked < ASKED_MOST {
            // it is starting, and nothing may be typed before the menu is looked at
            self.menu.asked += 1;
            self.ask_at = Some((self.now_ms)() + ASK_AGAIN_MS);
        } else {
            // none came, and a click on them would do nothing
            self.menu.lines.clear();
        }
        self.say(Say::Menu { chinese: self.menu.chinese, lines: self.menu.lines.clone() });
    }

    /// All that IBus said is heard, and there is time.
    pub fn rest(&mut self) {
        if std::mem::take(&mut self.arrived)
            && let Some(engine) = self.current
        {
            self.here(engine);
            self.menu.asked = 0;
            self.tell_menu(false);
        }
        let now = (self.now_ms)();
        if self.gone_at.is_some_and(|at| at <= now) {
            self.put_away(false);
        }
        if self.ask_at.is_some_and(|at| at <= now) {
            self.tell_menu(true);
        }
    }

    /// When [Shell::rest] is to be called again.
    pub fn wait_ms(&self) -> Option<u64> {
        let next = [self.gone_at, self.ask_at].into_iter().flatten().min()?;
        Some(next.saturating_sub((self.now_ms)()))
    }
}

pub fn is_secret(purpose: u32, hints: u32) -> bool {
    const HIDDEN: u32 = 1 << 12;
    matches!(purpose, 8 | 9) || hints & HIDDEN != 0
}

fn field(purpose: u32, hints: u32, client: &str) -> Field {
    const PRIVATE: u32 = 1 << 11;
    // digits, a number, a phone's, an address of the web or of mail, a date and a time
    let address = matches!(purpose, 2..=6 | 11..=13);
    // the same for all of Qt's and Wayland's programs, a terminal's too that does not say so
    let many = ["QIBusInputContext", "wayland"].contains(&client);
    let name = match client.split_once(':') {
        // GTK's module, with the program's number in brackets where it has no name
        Some((_, name)) if !name.starts_with('(') => name,
        Some(_) => "",
        None if client == "xim" => "",
        None => client,
    };
    let program = if many && purpose != 10 { Program::Ordinary } else { programs::kind(name, purpose == 10) };
    Field {
        secret: is_secret(purpose, hints),
        private: hints & PRIVATE != 0 || programs::is_ours(name),
        address,
        program,
        of: if many { 0 } else { programs::number(name) },
    }
}

fn characters(text: &str, utf16: u32) -> u32 {
    let mut left = utf16 as usize;
    let before = text.chars().take_while(|c| {
        let is = left > 0;
        left = left.saturating_sub(c.len_utf16());
        is
    });
    before.count() as u32
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy::{self, Ours, Shared};
    use youmo_wire::message::Request;

    const GEDIT: (&str, &str) = ("/org/freedesktop/IBus/InputContext_3", "gtk3-im:gedit");
    const SHIFT: u32 = 0xffe1;

    fn shell() -> (Shell<Ours>, Shared) {
        let (mut shell, world) = toy::shell(true);
        shell.made(1);
        shell.focus_in(1, GEDIT.0, GEDIT.1);
        shell.kind(1, 0, 0);
        shell.rest();
        shell.says();
        (shell, world)
    }

    fn types(shell: &mut Shell<Ours>, keys: &str) -> Vec<bool> {
        keys.chars().map(|c| shell.key(1, c as u32, 0, 0)).collect()
    }

    // what goes into the text, and the composition as last told
    fn text(shell: &mut Shell<Ours>) -> (String, Option<String>) {
        let mut all = (String::new(), None);
        for (_, say) in shell.says() {
            match say {
                Say::Commit(letters) => all.0 += &letters,
                Say::Composition(letters, _) => all.1 = Some(letters),
                _ => {}
            }
        }
        all
    }

    fn some(text: &str) -> Option<String> {
        Some(text.into())
    }

    #[test]
    fn nothing_is_put_in_where_ibus_or_the_program_does_it_and_the_letters_are_where_the_engine_went() {
        let (mut shell, _) = shell();
        types(&mut shell, "nihao");
        assert_eq!(text(&mut shell), (String::new(), some("ni hao")));
        // as GNOME leaves a field
        shell.kind(1, 0, 0);
        shell.reset(1);
        shell.focus_out(1);
        assert_eq!(text(&mut shell).0, "");
        shell.focus_in(1, GEDIT.0, GEDIT.1);
        types(&mut shell, "nihao");
        // as another input method is chosen
        shell.focus_out(1);
        shell.destroyed(1);
        assert_eq!(text(&mut shell).0, "");

        let (mut shell, world) = self::shell();
        types(&mut shell, "niha");
        world.borrow_mut().up = false;
        assert_eq!(types(&mut shell, "o "), [false, false]);
        assert_eq!(text(&mut shell), ("niha".into(), some("")));
    }

    #[test]
    fn a_field_that_turned_into_a_passwords_gets_none_of_the_letters() {
        let (mut shell, world) = shell();
        types(&mut shell, "ni");
        shell.says();
        shell.kind(1, 8, 0);
        assert_eq!(text(&mut shell), (String::new(), some("")), "with no key");
        // and turned back before a key: the letters are gone from the engine too
        shell.kind(1, 0, 0);
        types(&mut shell, "h");
        assert_eq!(text(&mut shell), (String::new(), some("h")));
        shell.kind(1, 8, 0);
        shell.says();
        assert_eq!(types(&mut shell, "n"), [false]);
        assert_eq!(text(&mut shell), (String::new(), None));
        // the next field, of which IBus says nothing, as it is a password's as well
        shell.focus_out(1);
        shell.focus_in(1, "/org/freedesktop/IBus/InputContext_9", "gtk3-im:kate");
        types(&mut shell, "n");
        let told =
            |r: &Request| if let Request::Focus { context: Some(9), field } = r { Some(field.secret) } else { None };
        assert_eq!(world.borrow().heard.iter().filter_map(told).collect::<Vec<_>>(), [true]);
    }

    #[test]
    fn a_field_is_told_as_what_it_is_and_once() {
        let of = |name| programs::number(name);
        let plain = Field { program: Program::Ordinary, ..Field::default() };
        for (purpose, hints, client, is) in [
            (0, 0, "gtk3-im:gedit", Field { of: of("gedit"), ..plain }),
            (0, 0, "gnome-shell", plain),
            (0, 0, "QIBusInputContext", plain),
            (10, 0, "gnome-shell", Field { program: Program::Terminal, ..plain }),
            (0, 0, "gtk4-im:kgx", Field { program: Program::Terminal, of: of("kgx"), ..plain }),
            (0, 0, "gtk3-im:(77)", Field { program: Program::Unknown, ..plain }),
            (0, 0, "xim", Field { program: Program::Unknown, ..plain }),
            (0, 0, "", Field { program: Program::Unknown, ..plain }),
            (0, 1 << 11, "gnome-shell", Field { private: true, ..plain }),
            (0, 0, "gtk3-im:youmo-settings", Field { private: true, of: of("youmo-settings"), ..plain }),
            (5, 0, "gnome-shell", Field { address: true, ..plain }),
            (8, 0, "gnome-shell", Field { secret: true, ..plain }),
            (9, 0, "gnome-shell", Field { secret: true, ..plain }),
            (0, 1 << 12, "gnome-shell", Field { secret: true, ..plain }),
        ] {
            assert_eq!(field(purpose, hints, client), is, "{purpose} {hints} {client}");
        }
        let (mut shell, world) = shell();
        types(&mut shell, "ni");
        shell.focus_in(1, GEDIT.0, GEDIT.1);
        shell.kind(1, 0, 0);
        types(&mut shell, "h");
        let focused = |r: &&Request| matches!(r, Request::Focus { .. });
        assert_eq!(world.borrow().heard.iter().filter(focused).count(), 1);
        assert_eq!(text(&mut shell).1, some("ni h"));
    }

    #[test]
    fn a_shift_turns_the_mode_with_the_letters_in_and_the_menu_is_told_of_it() {
        let (mut shell, _) = shell();
        types(&mut shell, "nihao");
        shell.says();
        shell.key(1, SHIFT, 42, 0);
        let says = shell.says();
        assert_eq!(says[0], (1, Say::Commit("nihao".into())));
        assert!(
            says.iter().any(|s| matches!(&s.1, Say::Menu { chinese: false, lines } if lines.len() == 3)),
            "{says:?}"
        );
        // by the panel, the field not in focus as GNOME's menu is open
        shell.focus_in(1, "/org/freedesktop/IBus/InputContext_1", "fake");
        shell.rest();
        assert!(matches!(&*shell.says(), [(1, Say::Menu { chinese: false, .. })]));
        shell.menu_pick(1, MODE);
        assert!(matches!(&*shell.says(), [(1, Say::Menu { chinese: true, .. })]));
        assert_eq!(types(&mut shell, "n"), [false], "in no field");
    }

    #[test]
    fn a_notice_goes_by_the_clock_and_takes_nothing_else_with_it() {
        let (mut shell, world) = shell();
        shell.key(1, SHIFT, 42, 0);
        assert!(shell.says().contains(&(1, Say::Above("英文".into()))));
        assert_eq!(shell.wait_ms(), Some(TELLS_MS as u64));
        world.borrow_mut().now += TELLS_MS as u64;
        shell.rest();
        assert_eq!(shell.says(), [(1, Say::Above(String::new()))]);
        assert_eq!(shell.wait_ms(), None);
        shell.key(1, SHIFT, 42, 0);
        types(&mut shell, "ni");
        assert_eq!(shell.wait_ms(), None, "a word is typed on");
    }

    #[test]
    fn the_menu_is_asked_for_till_the_engine_is_there_and_not_for_ever() {
        let (mut shell, world) = toy::shell(false);
        shell.focus_in(1, GEDIT.0, GEDIT.1);
        let mut asked = 0;
        shell.rest();
        while let Some(ms) = shell.wait_ms() {
            world.borrow_mut().now += ms;
            shell.rest();
            asked += 1;
        }
        assert_eq!(asked, ASKED_MOST);
        world.borrow_mut().up = true;
        // the link looks for one no more often
        world.borrow_mut().now += 60_000;
        types(&mut shell, " ");
        types(&mut shell, " ");
        assert!(matches!(shell.says().last(), Some((1, Say::Menu { lines, .. })) if lines.len() == 3));
    }

    #[test]
    fn a_key_repeats_only_where_the_program_tells_of_those_let_go() {
        let (mut shell, world) = shell();
        let mut press = |state| _ = shell.key(1, 0xff08, 14, state);
        [0, 0, RELEASED, 0, 0, RELEASED, 0].into_iter().for_each(&mut press);
        let repeat = |r: &Request| if let Request::Key { key, .. } = r { Some(key.repeat) } else { None };
        let all: Vec<_> = world.borrow().heard.iter().filter_map(repeat).collect();
        assert_eq!(all, [false, false, false, false, true, false, false]);
    }

    #[test]
    fn the_wheel_makes_no_repeat_of_a_key_typed_twice() {
        let (mut shell, world) = shell();
        shell.key(1, u32::from(b'n'), 49, 0);
        shell.wheel(1, true);
        shell.key(1, u32::from(b'n'), 49, 0);
        let repeats = |r: &Request| matches!(r, Request::Key { key, .. } if key.repeat);
        assert!(!world.borrow().heard.iter().any(repeats));
        let arrows = |r: &&Request| matches!(r, Request::Key { key, .. } if key.sym == DOWN.0 as i32);
        assert_eq!(world.borrow().heard.iter().filter(arrows).count(), 2);
    }

    #[test]
    fn the_cursor_is_told_in_characters() {
        assert_eq!([0, 1, 3, 9].map(|at| characters("你😀a", at)), [0, 1, 2, 3]);
    }
}
