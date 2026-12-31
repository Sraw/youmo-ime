//! The messages and their bytes: little-endian numbers, strings as UTF-8 with their length before them. One frame is a
//! `u32` length and that many bytes; what does not read whole is no message, and the connection ends.

use std::hash::{BuildHasher, RandomState};
use std::sync::OnceLock;

/// The longest frame's bytes after its length: a page of candidates is far under it.
pub const MAX_FRAME: usize = 64 * 1024;

/// A hardware key as fcitx has it: `states` as X11's, a modifier's own bit off as it goes down and on as it comes up.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Key {
    pub sym: i32,
    pub states: i32,
    pub up: bool,
    pub repeat: bool,
    /// Milliseconds on a clock of the caller's own, for telling a tap from a hold.
    pub time_ms: i64,
    /// Windows' virtual-key code, where the shortcuts are matched by the key and not by what the layout types on it;
    /// 0: not told (an older text service).
    pub vk: u16,
    /// The text service has the candidates and cannot show them now: a digit picks none of what the user cannot see.
    pub unseen: bool,
    /// The key typed a character with the right Alt (AltGr), which Windows gives as Ctrl and Alt and the text service
    /// tells without them: a shortcut set with it is still Ctrl+Alt.
    pub alt_gr: bool,
}

/// The program a field is in, as far as learning and marks go.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Program {
    /// Not told with the field: the engine goes by the process the connection is from.
    #[default]
    Untold,
    Ordinary,
    /// Nothing typed there is learned, marks are half-width, and English offers no words: a shell's are no dictionary's.
    Terminal,
    /// The shell could not tell, so nothing is learned there either.
    Unknown,
}

impl Program {
    fn read(byte: u8) -> Program {
        match byte {
            0 => Program::Untold,
            1 => Program::Ordinary,
            2 => Program::Terminal,
            _ => Program::Unknown,
        }
    }
}

/// What a field is to the engine. [Field::default]: one like any other.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Field {
    /// A password or the like: its keys are the program's, nothing is composed, shown or learned.
    pub secret: bool,
    /// Typed in as any, and nothing is learned of it.
    pub private: bool,
    /// A web address's, a search box's (a browser's address bar is one), an email's or a number's: English offers no
    /// words, so a digit goes in as itself.
    pub address: bool,
    /// Where one connection is for every program, as an input method framework's is.
    pub program: Program,
    /// There too: which of them it is, by [number]. 0: it cannot tell. All that one electron, python3 or java runs are the
    /// same one, where that is the name it goes by.
    pub of: u64,
}

impl Field {
    /// By what a thing said once in each program is kept: the program, and 0; or 0, and the field of `context`, where a
    /// connection for all of them cannot tell which it is. The latter is to be forgotten as the field is left: GNOME Shell
    /// has one for all programs.
    pub fn once(&self, context: u32) -> (u64, u32) {
        if self.of == 0 && self.program != Program::Untold { (0, context) } else { (self.of, 0) }
    }
}

/// A number for a program's name, the same for as long as this process lives; 0 for no name. Its key is made anew each
/// time, so that the number tells nobody the name.
pub fn number(name: &str) -> u64 {
    static KEY: OnceLock<RandomState> = OnceLock::new();
    if name.is_empty() { 0 } else { KEY.get_or_init(RandomState::new).hash_one(name).max(1) }
}

/// What the text service asks. `context` is one of its fields, by a number of its own.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Request {
    /// The first message; `client` names this text service for as long as it lives, over any number of connections.
    Hello {
        proto: u16,
        client: u64,
        version: String,
    },
    /// Whether [Request::Key] would do anything with the key. Changes nothing.
    WouldTake {
        context: u32,
        key: Key,
    },
    Key {
        context: u32,
        key: Key,
    },
    /// A key the program has instead, [Request::WouldTake] having said no; not answered.
    Seen {
        context: u32,
        key: Key,
    },
    /// The candidate at `index` of `page`, where that is what is on show still: [Shown::page].
    Pick {
        context: u32,
        page: u32,
        index: u32,
    },
    /// The page after or before `page`, whatever keys turn it.
    Turn {
        context: u32,
        page: u32,
        next: bool,
    },
    /// The card of the candidate at `index`, as a long press on a phone: [Shown::card].
    Hold {
        context: u32,
        page: u32,
        index: u32,
    },
    /// A row of the card `page`, by its id.
    Choose {
        context: u32,
        page: u32,
        row: u32,
    },
    /// What the mode's button offers; [Answer::Menu].
    Menu,
    /// A line of it, by its id.
    MenuPick {
        context: Option<u32>,
        id: String,
    },
    /// The field typed in now and what it is; None: none of this text service's. Said again where it turns into another
    /// kind. Nothing is learned in a field the engine was never told of.
    Focus {
        context: Option<u32>,
        field: Field,
    },
    /// 中 or else 英 from here on, as the user or the program turned it; what is typed goes in as at a switch by a key.
    Mode {
        context: Option<u32>,
        chinese: bool,
    },
    /// The program ended the composition itself: what is typed is dropped.
    Reset {
        context: u32,
    },
    /// A measurement for the engine's log, where it keeps one; not answered.
    Note(String),
    /// The text before the cursor, where nothing is composed: what is typed next is ranked by it. Said straight before
    /// the first key of a word, where the program tells the text at once: one read before what was typed since is of
    /// no use. Never of a field that is not to be read; not answered.
    Before {
        context: u32,
        text: Before,
    },
    /// How the talk goes, asked as [Voice::again_ms] has it, until an answer has no [Shown::voice]: the engine never
    /// speaks first, and who stops asking has the microphone closed.
    Voice(VoiceAsk),
}

/// What only the text service knows of a talk, told each time it asks.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct VoiceAsk {
    pub context: u32,
    /// What the field is at this moment: it may have turned into a password's.
    pub field: Field,
    /// The last piece that is in the field for sure: its talk and number.
    pub put: Option<(u32, u32)>,
    /// Whether the voice key is down by the system's word; None: it cannot be asked.
    pub down: Option<bool>,
    /// The mouse was clicked since the last asking.
    pub clicked: bool,
    /// A key waits for the last words, to go to the engine after them: nothing more is listened to.
    pub end: bool,
    /// Characters of underlined words left in the field as text, or taken by the program, all of this field since the
    /// text service began: told again where an answer is lost, they count once.
    pub left: u32,
}

/// In characters.
pub const BEFORE_MOST: usize = 64;
/// How long a notice is said, a sentence and no mode's name: as long as the phones say theirs.
pub const TELLS_MS: i64 = 8_000;

/// The last [BEFORE_MOST] characters of a program's text, however long the one it is made from. Not printed.
#[derive(Clone, Default, PartialEq, Eq)]
pub struct Before(String);

impl From<String> for Before {
    fn from(mut text: String) -> Before {
        if let Some((at, _)) = text.char_indices().rev().nth(BEFORE_MOST - 1) {
            text.drain(..at);
        }
        Before(text)
    }
}

impl From<&str> for Before {
    fn from(text: &str) -> Before {
        text.to_owned().into()
    }
}

impl std::ops::Deref for Before {
    type Target = str;

    fn deref(&self) -> &str {
        &self.0
    }
}

impl std::fmt::Debug for Before {
    fn fmt(&self, f: &mut std::fmt::Formatter) -> std::fmt::Result {
        f.write_str("…")
    }
}

impl Request {
    pub fn answered(&self) -> bool {
        !matches!(self, Request::Seen { .. } | Request::Note(_) | Request::Before { .. })
    }
}

/// A request as sent. `seq` only goes up over a client's life, so one the engine gets late or twice is known for it.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Envelope {
    pub seq: u64,
    /// On the machine's clock ([link::Ports::now_ms](crate::link::Ports::now_ms)): past it the caller has given the
    /// key to the program, and the engine must not act on it. `u64::MAX`: any time.
    pub expires_ms: u64,
    pub request: Request,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Candidate {
    pub label: String,
    pub text: String,
    /// Beside it, smaller; empty for none.
    pub comment: String,
    /// One for each character of `text`, or none at all.
    pub readings: Vec<String>,
}

/// The card of a candidate, on show in the candidates' place.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Card {
    pub title: String,
    pub lines: Vec<String>,
    pub rows: Vec<Row>,
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Row {
    /// None: to read, not to click.
    pub id: Option<u32>,
    pub text: String,
    pub comment: String,
}

/// A candidate's colours, as 0xAARRGGBB; none of them is 0.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub struct Ink {
    pub text: u32,
    pub label: u32,
    pub comment: u32,
}

/// The theme's, for the candidate window; lengths in dp.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Look {
    pub paper: u32,
    pub edge: u32,
    pub radius: u16,
    pub shadow: u32,
    pub shadow_blur: u16,
    pub plain: Ink,
    pub chosen: Ink,
    /// Under the highlighted one; 0: nothing.
    pub fill: u32,
    pub fill_radius: u16,
    pub head: u32,
    pub arrow: u32,
    /// The text's, in dp.
    pub size: u16,
    pub weight: u16,
    /// Room is kept over the candidates for their readings.
    pub reads: bool,
}

/// A line of the mode button's menu; one with no id parts the groups.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct MenuLine {
    pub id: String,
    pub label: String,
    pub checked: bool,
    /// One of several of which one is on.
    pub one_of: bool,
}

/// What a key did and what is on show after it.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Shown {
    /// The program does not get the key.
    pub taken: bool,
    /// Goes into the field, in place of the composition if there is one.
    pub commit: String,
    /// Characters the cursor goes back by once `commit` is in.
    pub cursor_back: u32,
    /// The composition after it; empty: none.
    pub preedit: String,
    /// In UTF-16 units of `preedit`.
    pub preedit_cursor: u32,
    /// Before the candidates: a mode's name.
    pub aux: String,
    /// What a click on a candidate or the card's rows says it was on: another number for other ones, 0 for none.
    pub page: u32,
    pub candidates: Vec<Candidate>,
    pub highlighted: Option<u32>,
    pub has_previous: bool,
    pub has_next: bool,
    /// 中, else 英.
    pub chinese: bool,
    /// Said beside the cursor for a moment: what a shortcut did. Empty: nothing new.
    pub tip: String,
    /// The candidates one under another.
    pub vertical: bool,
    pub card: Option<Box<Card>>,
    /// Wherever there is anything to have a window for.
    pub look: Option<Box<Look>>,
    /// Of a talk, `preedit` then being its words, spaces and all; only to who greets with [VOICE_PROTO] or later.
    pub voice: Option<Box<Voice>>,
}

/// The first messages' version with [Request::Voice].
pub const VOICE_PROTO: u16 = 10;

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Voice {
    /// The next [Request::Voice] is due after this long.
    pub again_ms: u32,
    /// The voice key, a keysym: whether it is down is [VoiceAsk::down].
    pub key: i32,
    /// [Shown::preedit] is words said, whose spaces are their own.
    pub spoken: bool,
    /// The talk is not over: a key would cut its last words off, unless [VoiceAsk::end] has them come first.
    pub lasts: bool,
    /// Goes into the field before `commit`, once, and is given again until [VoiceAsk::put] tells of it.
    pub piece: Option<Piece>,
}

/// Words said for good, `number` counting from 1 within the talk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Piece {
    pub talk: u32,
    pub number: u32,
    pub text: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Answer {
    /// `notes`: the engine keeps [Request::Note]s.
    Welcome {
        proto: u16,
        version: String,
        chinese: bool,
        notes: bool,
    },
    /// The engine does not speak the caller's version; its own.
    Refused {
        proto: u16,
    },
    Would(bool),
    Shown(Shown),
    Menu(Vec<MenuLine>),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Reply {
    /// The envelope's it answers.
    pub seq: u64,
    /// What the engine took of the round trip.
    pub engine_us: u32,
    pub answer: Answer,
}

struct Writer(Vec<u8>);

impl Writer {
    // room for the frame's length, written last
    fn new() -> Writer {
        Writer(vec![0; 4])
    }

    fn u8(&mut self, v: u8) {
        self.0.push(v);
    }

    fn bool(&mut self, v: bool) {
        self.u8(v.into());
    }

    fn u16(&mut self, v: u16) {
        self.0.extend(v.to_le_bytes());
    }

    fn u32(&mut self, v: u32) {
        self.0.extend(v.to_le_bytes());
    }

    fn i32(&mut self, v: i32) {
        self.0.extend(v.to_le_bytes());
    }

    fn u64(&mut self, v: u64) {
        self.0.extend(v.to_le_bytes());
    }

    fn option(&mut self, v: Option<u32>) {
        self.bool(v.is_some());
        self.u32(v.unwrap_or(0));
    }

    fn text(&mut self, v: &str) {
        self.u32(v.len() as u32);
        self.0.extend(v.as_bytes());
    }

    fn list<T>(&mut self, all: &[T], one: impl Fn(&mut Writer, &T)) {
        self.u32(all.len() as u32);
        all.iter().for_each(|v| one(self, v));
    }

    fn ink(&mut self, ink: &Ink) {
        [ink.text, ink.label, ink.comment].into_iter().for_each(|c| self.u32(c));
    }

    fn look(&mut self, l: &Look) {
        [l.paper, l.edge, l.shadow, l.fill, l.head, l.arrow].into_iter().for_each(|c| self.u32(c));
        [l.radius, l.shadow_blur, l.fill_radius, l.size, l.weight].into_iter().for_each(|v| self.u16(v));
        self.ink(&l.plain);
        self.ink(&l.chosen);
        self.bool(l.reads);
    }

    fn key(&mut self, context: u32, k: &Key) {
        self.u32(context);
        self.i32(k.sym);
        self.i32(k.states);
        self.bool(k.up);
        self.bool(k.repeat);
        self.0.extend(k.time_ms.to_le_bytes());
        self.u16(k.vk);
        self.bool(k.unseen);
        self.bool(k.alt_gr);
    }

    fn field(&mut self, f: &Field) {
        self.bool(f.secret);
        self.bool(f.private);
        self.bool(f.address);
        self.u8(f.program as u8);
        self.u64(f.of);
    }

    fn frame(mut self) -> Vec<u8> {
        let len = (self.0.len() - 4) as u32;
        self.0[..4].copy_from_slice(&len.to_le_bytes());
        self.0
    }
}

// a field, all of it told
const FIELD_BYTES: usize = 12;

struct Reader<'a>(&'a [u8]);

impl<'a> Reader<'a> {
    fn bytes(&mut self, n: usize) -> Option<&'a [u8]> {
        let (head, rest) = self.0.split_at_checked(n)?;
        self.0 = rest;
        Some(head)
    }

    fn array<const N: usize>(&mut self) -> Option<[u8; N]> {
        self.bytes(N)?.try_into().ok()
    }

    fn u8(&mut self) -> Option<u8> {
        self.array::<1>().map(|b| b[0])
    }

    fn bool(&mut self) -> Option<bool> {
        match self.u8()? {
            0 => Some(false),
            1 => Some(true),
            _ => None,
        }
    }

    fn u16(&mut self) -> Option<u16> {
        self.array().map(u16::from_le_bytes)
    }

    fn u32(&mut self) -> Option<u32> {
        self.array().map(u32::from_le_bytes)
    }

    fn i32(&mut self) -> Option<i32> {
        self.array().map(i32::from_le_bytes)
    }

    fn u64(&mut self) -> Option<u64> {
        self.array().map(u64::from_le_bytes)
    }

    fn option(&mut self) -> Option<Option<u32>> {
        let some = self.bool()?;
        let v = self.u32()?;
        Some(some.then_some(v))
    }

    fn text(&mut self) -> Option<String> {
        let len = self.u32()? as usize;
        std::str::from_utf8(self.bytes(len)?).ok().map(str::to_owned)
    }

    // not made as large as the count says before anything of it is read
    fn list<T>(&mut self, mut one: impl FnMut(&mut Self) -> Option<T>) -> Option<Vec<T>> {
        let n = self.u32()?;
        (0..n).map(|_| one(self)).collect()
    }

    fn ink(&mut self) -> Option<Ink> {
        Some(Ink { text: self.u32()?, label: self.u32()?, comment: self.u32()? })
    }

    fn look(&mut self) -> Option<Look> {
        let (paper, edge, shadow) = (self.u32()?, self.u32()?, self.u32()?);
        let (fill, head, arrow) = (self.u32()?, self.u32()?, self.u32()?);
        let (radius, shadow_blur, fill_radius) = (self.u16()?, self.u16()?, self.u16()?);
        let (size, weight) = (self.u16()?, self.u16()?);
        let (plain, chosen, reads) = (self.ink()?, self.ink()?, self.bool()?);
        Some(Look {
            paper,
            edge,
            radius,
            shadow,
            shadow_blur,
            plain,
            chosen,
            fill,
            fill_radius,
            head,
            arrow,
            size,
            weight,
            reads,
        })
    }

    fn key(&mut self) -> Option<(u32, Key)> {
        let context = self.u32()?;
        let (sym, states, up, repeat) = (self.i32()?, self.i32()?, self.bool()?, self.bool()?);
        let time_ms = self.array().map(i64::from_le_bytes)?;
        // an older text service says nothing more: a key is the last of its message
        let (vk, unseen) = if self.0.is_empty() { (0, false) } else { (self.u16()?, self.bool()?) };
        let alt_gr = if self.0.is_empty() { false } else { self.bool()? };
        Some((context, Key { sym, states, up, repeat, time_ms, vk, unseen, alt_gr }))
    }

    fn field(&mut self) -> Option<Field> {
        let (secret, private) = (self.bool()?, self.bool()?);
        // an older text service says nothing more
        let address = if self.0.is_empty() { false } else { self.bool()? };
        let program = if self.0.is_empty() { Program::Untold } else { Program::read(self.u8()?) };
        let of = if self.0.is_empty() { 0 } else { self.u64()? };
        Some(Field { secret, private, address, program, of })
    }

    fn end<T>(self, v: T) -> Option<T> {
        self.0.is_empty().then_some(v)
    }
}

/// The length a frame starts with; None for one no frame has.
pub fn frame_length(head: [u8; 4]) -> Option<usize> {
    let len = u32::from_le_bytes(head) as usize;
    (1..=MAX_FRAME).contains(&len).then_some(len)
}

impl Envelope {
    /// The whole frame, its length first.
    pub fn frame(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.seq);
        w.u64(self.expires_ms);
        match &self.request {
            Request::Hello { proto, client, version } => {
                w.u8(0);
                w.u16(*proto);
                w.u64(*client);
                w.text(version);
            }
            Request::WouldTake { context, key } => {
                w.u8(1);
                w.key(*context, key);
            }
            Request::Key { context, key } => {
                w.u8(2);
                w.key(*context, key);
            }
            Request::Seen { context, key } => {
                w.u8(3);
                w.key(*context, key);
            }
            Request::Pick { context, page, index } => {
                w.u8(4);
                w.u32(*context);
                w.u32(*page);
                w.u32(*index);
            }
            Request::Focus { context, field } => {
                w.u8(5);
                w.option(*context);
                w.field(field);
            }
            Request::Reset { context } => {
                w.u8(6);
                w.u32(*context);
            }
            Request::Note(text) => {
                w.u8(7);
                w.text(text);
            }
            Request::Before { context, text } => {
                w.u8(14);
                w.u32(*context);
                w.text(text);
            }
            Request::Mode { context, chinese } => {
                w.u8(8);
                w.option(*context);
                w.bool(*chinese);
            }
            Request::Hold { context, page, index } => {
                w.u8(9);
                w.u32(*context);
                w.u32(*page);
                w.u32(*index);
            }
            Request::Choose { context, page, row } => {
                w.u8(10);
                w.u32(*context);
                w.u32(*page);
                w.u32(*row);
            }
            Request::Menu => w.u8(11),
            Request::MenuPick { context, id } => {
                w.u8(12);
                w.option(*context);
                w.text(id);
            }
            Request::Turn { context, page, next } => {
                w.u8(13);
                w.u32(*context);
                w.u32(*page);
                w.bool(*next);
            }
            Request::Voice(ask) => {
                w.u8(15);
                w.u32(ask.context);
                let (talk, number) = ask.put.unwrap_or_default();
                w.bool(ask.put.is_some());
                w.u32(talk);
                w.u32(number);
                w.option(ask.down.map(u32::from));
                w.bool(ask.clicked);
                w.bool(ask.end);
                w.u32(ask.left);
                w.field(&ask.field);
            }
        }
        w.frame()
    }

    /// From a frame's bytes after its length.
    pub fn read(bytes: &[u8]) -> Option<Envelope> {
        let mut r = Reader(bytes);
        let (seq, expires_ms) = (r.u64()?, r.u64()?);
        let request = match r.u8()? {
            0 => Request::Hello { proto: r.u16()?, client: r.u64()?, version: r.text()? },
            1 => r.key().map(|(context, key)| Request::WouldTake { context, key })?,
            2 => r.key().map(|(context, key)| Request::Key { context, key })?,
            3 => r.key().map(|(context, key)| Request::Seen { context, key })?,
            4 => Request::Pick { context: r.u32()?, page: r.u32()?, index: r.u32()? },
            5 => {
                let context = r.option()?;
                Request::Focus { context, field: r.field()? }
            }
            6 => Request::Reset { context: r.u32()? },
            7 => Request::Note(r.text()?),
            8 => Request::Mode { context: r.option()?, chinese: r.bool()? },
            9 => Request::Hold { context: r.u32()?, page: r.u32()?, index: r.u32()? },
            10 => Request::Choose { context: r.u32()?, page: r.u32()?, row: r.u32()? },
            11 => Request::Menu,
            12 => Request::MenuPick { context: r.option()?, id: r.text()? },
            13 => Request::Turn { context: r.u32()?, page: r.u32()?, next: r.bool()? },
            14 => Request::Before { context: r.u32()?, text: r.text()?.into() },
            15 => {
                let (context, some, talk, number) = (r.u32()?, r.bool()?, r.u32()?, r.u32()?);
                let (down, clicked) = (r.option()?.map(|d| d != 0), r.bool()?);
                let (end, left) = (r.bool()?, r.u32()?);
                let put = some.then_some((talk, number));
                // whole: every text service that asks says all of it
                if r.0.len() != FIELD_BYTES {
                    return None;
                }
                Request::Voice(VoiceAsk { context, field: r.field()?, put, down, clicked, end, left })
            }
            _ => return None,
        };
        r.end(Envelope { seq, expires_ms, request })
    }
}

impl Reply {
    /// The whole frame, its length first.
    pub fn frame(&self) -> Vec<u8> {
        let mut w = Writer::new();
        w.u64(self.seq);
        w.u32(self.engine_us);
        match &self.answer {
            Answer::Welcome { proto, version, chinese, notes } => {
                w.u8(0);
                w.u16(*proto);
                w.text(version);
                w.bool(*chinese);
                w.bool(*notes);
            }
            Answer::Refused { proto } => {
                w.u8(1);
                w.u16(*proto);
            }
            Answer::Would(take) => {
                w.u8(2);
                w.bool(*take);
            }
            Answer::Shown(s) => {
                w.u8(3);
                w.bool(s.taken);
                w.text(&s.commit);
                w.u32(s.cursor_back);
                w.text(&s.preedit);
                w.u32(s.preedit_cursor);
                w.text(&s.aux);
                w.u32(s.page);
                w.list(&s.candidates, |w, c| {
                    w.text(&c.label);
                    w.text(&c.text);
                    w.text(&c.comment);
                    w.list(&c.readings, |w, r| w.text(r));
                });
                w.option(s.highlighted);
                w.bool(s.has_previous);
                w.bool(s.has_next);
                w.bool(s.chinese);
                w.text(&s.tip);
                w.bool(s.vertical);
                w.bool(s.card.is_some());
                if let Some(card) = &s.card {
                    w.text(&card.title);
                    w.list(&card.lines, |w, l| w.text(l));
                    w.list(&card.rows, |w, row| {
                        w.option(row.id);
                        w.text(&row.text);
                        w.text(&row.comment);
                    });
                }
                w.bool(s.look.is_some());
                if let Some(look) = &s.look {
                    w.look(look);
                }
                // nothing where there is no talk, as an older text service reads no further
                if let Some(voice) = &s.voice {
                    w.u32(voice.again_ms);
                    w.u32(voice.key as u32);
                    w.bool(voice.spoken);
                    w.bool(voice.lasts);
                    w.bool(voice.piece.is_some());
                    if let Some(piece) = &voice.piece {
                        w.u32(piece.talk);
                        w.u32(piece.number);
                        w.text(&piece.text);
                    }
                }
            }
            Answer::Menu(lines) => {
                w.u8(4);
                w.list(lines, |w, l| {
                    w.text(&l.id);
                    w.text(&l.label);
                    w.bool(l.checked);
                    w.bool(l.one_of);
                });
            }
        }
        w.frame()
    }

    /// From a frame's bytes after its length.
    pub fn read(bytes: &[u8]) -> Option<Reply> {
        let mut r = Reader(bytes);
        let (seq, engine_us) = (r.u64()?, r.u32()?);
        let answer =
            match r.u8()? {
                0 => Answer::Welcome { proto: r.u16()?, version: r.text()?, chinese: r.bool()?, notes: r.bool()? },
                1 => Answer::Refused { proto: r.u16()? },
                2 => Answer::Would(r.bool()?),
                3 => Answer::Shown(Shown {
                    taken: r.bool()?,
                    commit: r.text()?,
                    cursor_back: r.u32()?,
                    preedit: r.text()?,
                    preedit_cursor: r.u32()?,
                    aux: r.text()?,
                    page: r.u32()?,
                    candidates: r.list(|r| {
                        let (label, text, comment) = (r.text()?, r.text()?, r.text()?);
                        Some(Candidate { label, text, comment, readings: r.list(Reader::text)? })
                    })?,
                    highlighted: r.option()?,
                    has_previous: r.bool()?,
                    has_next: r.bool()?,
                    chinese: r.bool()?,
                    tip: r.text()?,
                    vertical: r.bool()?,
                    card: if r.bool()? {
                        let (title, lines) = (r.text()?, r.list(Reader::text)?);
                        let row = |r: &mut Reader| Some(Row { id: r.option()?, text: r.text()?, comment: r.text()? });
                        Some(Box::new(Card { title, lines, rows: r.list(row)? }))
                    } else {
                        None
                    },
                    look: if r.bool()? { Some(Box::new(r.look()?)) } else { None },
                    voice: if r.0.is_empty() {
                        None
                    } else {
                        let (again_ms, key) = (r.u32()?, r.u32()? as i32);
                        let (spoken, lasts) = (r.bool()?, r.bool()?);
                        let piece = |r: &mut Reader| Some(Piece { talk: r.u32()?, number: r.u32()?, text: r.text()? });
                        let piece = if r.bool()? { Some(piece(&mut r)?) } else { None };
                        Some(Box::new(Voice { again_ms, key, spoken, lasts, piece }))
                    },
                }),
                4 => Answer::Menu(r.list(|r| {
                    Some(MenuLine { id: r.text()?, label: r.text()?, checked: r.bool()?, one_of: r.bool()? })
                })?),
                _ => return None,
            };
        r.end(Reply { seq, engine_us, answer })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_program_has_one_number_and_none_without_a_name() {
        assert_eq!((number(""), number("a")), (0, number("a")));
        assert!(number("a") != 0 && number("a") != number("b"));
    }

    fn requests() -> Vec<Request> {
        let (vk, unseen, alt_gr) = (0xbf, true, true);
        let key = Key { sym: 0xffe1, states: -1, up: true, repeat: true, time_ms: i64::MIN, vk, unseen, alt_gr };
        vec![
            Request::Hello { proto: 1, client: u64::MAX, version: "0.8.0".into() },
            Request::WouldTake { context: 1, key },
            Request::Key { context: 2, key: Key::default() },
            Request::Seen { context: u32::MAX, key },
            Request::Pick { context: 3, page: 5, index: 4 },
            Request::Focus { context: Some(0), field: Field { secret: true, ..Field::default() } },
            Request::Focus {
                context: None,
                field: Field {
                    private: true,
                    address: true,
                    program: Program::Terminal,
                    of: u64::MAX,
                    ..Field::default()
                },
            },
            Request::Reset { context: 9 },
            Request::Note("key 120 us".into()),
            Request::Mode { context: Some(3), chinese: true },
            Request::Mode { context: None, chinese: false },
            Request::Hold { context: 1, page: 6, index: 2 },
            Request::Choose { context: 1, page: 7, row: 3 },
            Request::Menu,
            Request::MenuPick { context: Some(1), id: "engine-pinyin".into() },
            Request::Turn { context: 1, page: 8, next: true },
            Request::Before { context: 1, text: "今天".into() },
            Request::Voice(VoiceAsk::default()),
            Request::Voice(VoiceAsk {
                context: 4,
                field: Field { private: true, of: 7, ..Field::default() },
                put: Some((2, 3)),
                down: Some(false),
                clicked: true,
                end: true,
                left: 70_000,
            }),
        ]
    }

    fn answers() -> Vec<Answer> {
        let candidate = |t: &str| Candidate { label: "1".into(), text: t.into(), ..Candidate::default() };
        let read =
            Candidate { comment: "ni".into(), readings: vec!["nǐ".into(), String::new()], ..candidate("你啊") };
        let ink = |n: u32| Ink { text: n, label: n + 1, comment: n + 2 };
        let look = Look {
            paper: 1,
            edge: 2,
            radius: 3,
            shadow: 4,
            shadow_blur: 5,
            plain: ink(6),
            chosen: ink(9),
            fill: 12,
            fill_radius: 13,
            head: 14,
            arrow: 15,
            size: 16,
            weight: 17,
            reads: true,
        };
        let row = |id| Row { id, text: "固定首位".into(), comment: "x".into() };
        let card =
            Card { title: "银行".into(), lines: vec!["yín háng".into()], rows: vec![row(Some(0)), row(None)] };
        vec![
            Answer::Welcome { proto: 1, version: "0.8.0".into(), chinese: true, notes: false },
            Answer::Refused { proto: 7 },
            Answer::Would(true),
            Answer::Shown(Shown::default()),
            Answer::Shown(Shown {
                taken: true,
                commit: "你".into(),
                cursor_back: 1,
                preedit: "ni hao".into(),
                preedit_cursor: 6,
                aux: "拼".into(),
                page: 9,
                candidates: vec![candidate("你好"), candidate(""), read],
                highlighted: Some(1),
                has_previous: false,
                has_next: true,
                chinese: true,
                tip: "繁体中文".into(),
                vertical: true,
                card: Some(Box::new(card)),
                look: Some(Box::new(look)),
                voice: None,
            }),
            Answer::Shown(Shown { voice: Some(Box::default()), ..Shown::default() }),
            Answer::Shown(Shown {
                preedit: "hello world".into(),
                voice: Some(Box::new(Voice {
                    again_ms: 100,
                    key: 0xffe4,
                    spoken: true,
                    lasts: true,
                    piece: Some(Piece { talk: 2, number: 3, text: "你好，".into() }),
                })),
                ..Shown::default()
            }),
            Answer::Menu(Vec::new()),
            Answer::Menu(vec![
                MenuLine { id: "engine-pinyin".into(), label: "拼音".into(), checked: true, one_of: true },
                MenuLine::default(),
            ]),
        ]
    }

    #[test]
    fn what_is_written_is_what_is_read() {
        for request in requests() {
            let e = Envelope { seq: 7, expires_ms: u64::MAX, request };
            let frame = e.frame();
            let head = frame[..4].try_into().unwrap();
            assert_eq!(frame_length(head), Some(frame.len() - 4));
            assert_eq!(Envelope::read(&frame[4..]), Some(e));
        }
        for answer in answers() {
            let r = Reply { seq: 1 << 40, engine_us: 250, answer };
            assert_eq!(Reply::read(&r.frame()[4..]), Some(r));
        }
    }

    #[test]
    fn the_text_before_is_its_last_64_characters_whoever_wrote_the_frame_and_is_not_printed() {
        let of = |n: usize| "😀".repeat(n);
        assert_eq!(&*Before::from(format!("好{}", of(64))), of(64));
        assert_eq!(&*Before::from(format!("好{}", of(63))), format!("好{}", of(63)));
        let request = Request::Before { context: 1, text: Before(of(65)) };
        assert!(!request.answered(), "no key waits for it");
        let frame = Envelope { seq: 1, expires_ms: 1, request }.frame();
        let read = Envelope::read(&frame[4..]).unwrap();
        assert_eq!(read.request, Request::Before { context: 1, text: of(64).as_str().into() });
        assert!(!format!("{read:?}").contains('😀'), "{read:?}");
    }

    #[test]
    fn a_frame_cut_short_or_with_more_after_it_is_no_message() {
        for request in requests() {
            let frame = Envelope { seq: 7, expires_ms: 9, request: request.clone() }.frame();
            // a Focus without its program's number, and the byte or two before that, a key without its last four (test.2's) or its last one, is an older one's
            let end = frame.len();
            let (last, more) = match request {
                Request::Focus { .. } => (end - 10, end - 7..end),
                Request::WouldTake { .. } | Request::Key { .. } | Request::Seen { .. } => (end - 4, end - 3..end - 1),
                _ => (end, 0..0),
            };
            for cut in (4..last).chain(more) {
                assert_eq!(Envelope::read(&frame[4..cut]), None);
            }
            assert_eq!(Envelope::read(&[&frame[4..], &[0]].concat()), None);
        }
        let older = Envelope {
            seq: 7,
            expires_ms: 9,
            request: requests().into_iter().rfind(|r| matches!(r, Request::Focus { .. })).unwrap(),
        }
        .frame();
        // 3's says neither what is typed there nor the program, 4's and 5's the first, 7's not which it is
        let field = Field { private: true, ..Field::default() };
        let typed = Field { address: true, ..field };
        for (cut, field) in [(10, field), (9, typed), (8, Field { program: Program::Terminal, ..typed })] {
            let request = Request::Focus { context: None, field };
            assert_eq!(Envelope::read(&older[4..older.len() - cut]), Some(Envelope { seq: 7, expires_ms: 9, request }));
        }
        let unheard = [&older[4..older.len() - 9], &[9]].concat();
        let request =
            Request::Focus { context: None, field: Field { address: true, program: Program::Unknown, ..field } };
        assert_eq!(Envelope::read(&unheard), Some(Envelope { seq: 7, expires_ms: 9, request }));
        let key = Key { sym: 0x2f, states: 5, time_ms: 3, vk: 0xbf, unseen: true, alt_gr: true, ..Key::default() };
        let older = Envelope { seq: 7, expires_ms: 9, request: Request::Key { context: 2, key } }.frame();
        let request = Request::Key { context: 2, key: Key { vk: 0, unseen: false, alt_gr: false, ..key } };
        assert_eq!(Envelope::read(&older[4..older.len() - 4]), Some(Envelope { seq: 7, expires_ms: 9, request }));
        let request = Request::Key { context: 2, key: Key { alt_gr: false, ..key } };
        assert_eq!(Envelope::read(&older[4..older.len() - 1]), Some(Envelope { seq: 7, expires_ms: 9, request }));
        for answer in answers() {
            let frame = Reply { seq: 7, engine_us: 9, answer: answer.clone() }.frame();
            // without its talk an answer is one of no talk, as an older text service has them all
            let no_talk = match answer {
                Answer::Shown(shown) if shown.voice.is_some() => {
                    let reply = Reply { seq: 7, engine_us: 9, answer: Answer::Shown(Shown { voice: None, ..shown }) };
                    let end = reply.frame().len();
                    assert_eq!(Reply::read(&frame[4..end]), Some(reply));
                    end
                }
                _ => frame.len(),
            };
            for cut in (4..frame.len()).filter(|cut| *cut != no_talk) {
                assert_eq!(Reply::read(&frame[4..cut]), None);
            }
        }
    }

    #[test]
    fn a_length_no_frame_has_is_refused_before_anything_is_read() {
        assert_eq!(frame_length([0; 4]), None);
        assert_eq!(frame_length((MAX_FRAME as u32 + 1).to_le_bytes()), None);
        assert_eq!(frame_length(u32::MAX.to_le_bytes()), None);
        // a string or a list said to be longer than the frame
        let mut note = Envelope { seq: 1, expires_ms: 1, request: Request::Note("abc".into()) }.frame();
        note[21..25].copy_from_slice(&u32::MAX.to_le_bytes());
        assert_eq!(Envelope::read(&note[4..]), None);
    }
}
