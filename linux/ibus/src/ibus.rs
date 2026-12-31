//! IBus's half of the conversation: its calls on the engines this program has, and the texts, lists and menus as it
//! reads them, which are the ones its library writes.

use crate::shell::{List, MODE, Say, Shell, is_secret};
use std::collections::{HashMap, VecDeque};
use std::sync::mpsc::{Receiver, RecvTimeoutError, TryRecvError, channel};
use std::time::Duration;
use youmo_wire::link::Ports;
use youmo_wire::message::MenuLine;
use zbus::blocking::{Connection, MessageIterator};
use zbus::message::{Flags, Message, Type};
use zbus::zvariant::{OwnedValue, Structure, Value};

const FACTORY: &str = "/org/freedesktop/IBus/Factory";
const ENGINES: &str = "/org/freedesktop/IBus/Engine/";
const ENGINE: &str = "org.freedesktop.IBus.Engine";
/// The engine's name in `data/youmo.xml`.
const OURS: &str = "youmo";

const NO_METHOD: &str = "org.freedesktop.DBus.Error.UnknownMethod";

/// Answers IBus until it goes. The calls are heard before `ready`, by which it may learn that this program is there.
pub fn serve<P: Ports>(
    bus: &Connection,
    mut shell: Shell<P>,
    ready: impl FnOnce() -> zbus::Result<()>,
) -> zbus::Result<()> {
    let mut calls = Calls { heard: ibuss(bus), waiting: VecDeque::new() };
    ready()?;
    let mut made = 0;
    while let Some(message) = calls.next(|| {
        shell.rest();
        tell(bus, shell.says()).map(|()| shell.wait_ms())
    })? {
        let to = addressed(&message);
        let composing = shell.composing();
        let answer = match message.header().path().map(|p| p.as_str()) {
            Some(FACTORY) => factory(&message, &mut shell, &mut made),
            _ => to.and_then(|engine| asked(&message, &mut shell, engine)),
        };
        // what a key did is there before the program knows whose the key is
        let mut says = shell.says();
        if !says.is_empty() {
            calls.outrun(&mut says, composing);
        }
        tell(bus, says)?;
        if message.primary_header().flags().contains(Flags::NoReplyExpected) {
            continue;
        }
        match answer {
            Some(answer) => bus.send(&answer.reply(&message)?)?,
            None => bus.reply_error(&message.header(), NO_METHOD, &"none here")?,
        }
    }
    Ok(())
}

// Its calls alone. IBus names no destination; what it passes on of another program on its bus has one, and says as its
// sender whatever that likes. By such a call a password's field would be made an ordinary one.
fn ibuss(bus: &Connection) -> Receiver<Message> {
    let (to, calls) = channel();
    let heard = MessageIterator::from(bus);
    let bus = bus.clone();
    std::thread::spawn(move || {
        for message in heard.map_while(Result::ok).filter(|m| m.message_type() == Type::MethodCall) {
            if message.header().destination().is_none() {
                if to.send(message).is_err() {
                    break;
                }
            } else if !message.primary_header().flags().contains(Flags::NoReplyExpected) {
                let _ = bus.reply_error(&message.header(), "org.freedesktop.DBus.Error.AccessDenied", &"IBus alone");
            }
        }
    });
    calls
}

fn addressed(message: &Message) -> Option<u32> {
    message.header().path()?.as_str().strip_prefix(ENGINES)?.parse().ok()
}

struct Calls {
    heard: Receiver<Message>,
    waiting: VecDeque<Message>,
}

impl Calls {
    // `rests` is called where none is there for now, and gives how long to wait at most.
    fn next(&mut self, mut rests: impl FnMut() -> zbus::Result<Option<u64>>) -> zbus::Result<Option<Message>> {
        loop {
            if let Some(message) = self.waiting.pop_front() {
                return Ok(Some(message));
            }
            match self.heard.try_recv() {
                Ok(message) => return Ok(Some(message)),
                Err(TryRecvError::Disconnected) => return Ok(None),
                Err(TryRecvError::Empty) => {}
            }
            let heard = match rests()? {
                Some(ms) => self.heard.recv_timeout(Duration::from_millis(ms)),
                None => self.heard.recv().map_err(|_| RecvTimeoutError::Disconnected),
            };
            match heard {
                Ok(message) => return Ok(Some(message)),
                Err(RecvTimeoutError::Disconnected) => return Ok(None),
                Err(RecvTimeoutError::Timeout) => {}
            }
        }
    }

    // While the engine was waited for the user may have gone on. What is told now goes to the field they are in, and the
    // letters that were on show are in the one they left.
    fn outrun(&mut self, says: &mut Vec<(u32, Say)>, composing: bool) {
        self.waiting.extend(self.heard.try_iter());
        for message in &self.waiting {
            let engine = addressed(message);
            // which of what is told of that engine still is
            let still: &dyn Fn(&Say) -> bool = match message.header().member().map(|m| m.as_str()) {
                Some("FocusOut" | "FocusOutId" | "Disable" | "Destroy") => &|say| matches!(say, Say::Menu { .. }),
                // IBus clears nothing by itself then
                Some("Set") if kind(message).is_some_and(|(purpose, hints)| is_secret(purpose, hints)) => {
                    &|say| match say {
                        Say::Commit(_) | Say::Key(..) => false,
                        Say::Composition(text, _) | Say::Above(text) => text.is_empty(),
                        Say::List(list) => list.is_none(),
                        Say::Menu { .. } => true,
                    }
                }
                Some("Reset") => &|say| match say {
                    // IBus has none there any more, and would not be told again that it is gone
                    Say::Composition(..) => false,
                    Say::Commit(_) | Say::Key(..) => !composing,
                    _ => true,
                },
                _ => continue,
            };
            says.retain(|(of, say)| Some(*of) != engine || still(say));
        }
    }
}

// what a call says of the field, where it does
fn kind(message: &Message) -> Option<(u32, u32)> {
    let body = message.body();
    let (_, name, value): (&str, &str, Value) = body.deserialize().ok()?;
    if name == "ContentType" { value.try_into().ok() } else { None }
}

enum Answer {
    Done,
    Taken(bool),
    Path(String),
    Is(Value<'static>),
    All(HashMap<&'static str, Value<'static>>),
}

impl Answer {
    fn reply(self, to: &Message) -> zbus::Result<Message> {
        let reply = Message::method_return(&to.header())?;
        match self {
            Answer::Done => reply.build(&()),
            Answer::Taken(is) => reply.build(&is),
            Answer::Path(path) => reply.build(&zbus::zvariant::ObjectPath::try_from(path)?),
            Answer::Is(value) => reply.build(&value),
            Answer::All(all) => reply.build(&all),
        }
    }
}

fn factory<P: Ports>(message: &Message, shell: &mut Shell<P>, made: &mut u32) -> Option<Answer> {
    let body = message.body();
    match message.header().member()?.as_str() {
        "CreateEngine" if body.deserialize::<&str>().ok()? == OURS => {
            *made += 1;
            shell.made(*made);
            Some(Answer::Path(format!("{ENGINES}{made}")))
        }
        _ => None,
    }
}

// None: not a call this has
fn asked<P: Ports>(message: &Message, shell: &mut Shell<P>, engine: u32) -> Option<Answer> {
    let body = message.body();
    match message.header().member()?.as_str() {
        "ProcessKeyEvent" => {
            let (sym, code, state) = body.deserialize().ok()?;
            return Some(Answer::Taken(shell.key(engine, sym, code, state)));
        }
        "FocusInId" => {
            let (path, client): (&str, &str) = body.deserialize().ok()?;
            shell.focus_in(engine, path, client);
        }
        // before IBus knows that we want the other
        "FocusIn" => shell.focus_in(engine, "", ""),
        "FocusOut" | "FocusOutId" | "Disable" => shell.focus_out(engine),
        "Destroy" => shell.destroyed(engine),
        "Reset" => shell.reset(engine),
        "SetCapabilities" => shell.can(engine, body.deserialize().ok()?),
        "SetSurroundingText" => {
            let (text, cursor, anchor): (Value, u32, u32) = body.deserialize().ok()?;
            shell.before(engine, words(&text)?, cursor, anchor);
        }
        "CandidateClicked" => {
            let (index, button, _): (u32, u32, u32) = body.deserialize().ok()?;
            shell.click(engine, index, button);
        }
        "PageUp" => shell.turn(engine, false),
        "PageDown" => shell.turn(engine, true),
        "CursorUp" => shell.wheel(engine, false),
        "CursorDown" => shell.wheel(engine, true),
        "PropertyActivate" => {
            let (id, _): (&str, u32) = body.deserialize().ok()?;
            shell.menu_pick(engine, id);
        }
        "Enable"
        | "SetCursorLocation"
        | "PropertyShow"
        | "PropertyHide"
        | "ProcessHandWritingEvent"
        | "CancelHandWriting"
        | "PanelExtensionReceived"
        | "PanelExtensionRegisterKeys"
        | "Ping" => {}
        "Set" => {
            let _: (&str, &str, Value) = body.deserialize().ok()?;
            if let Some((purpose, hints)) = kind(message) {
                shell.kind(engine, purpose, hints);
            }
        }
        "Get" => {
            let (_, name): (&str, &str) = body.deserialize().ok()?;
            return wants().remove(name).map(Answer::Is);
        }
        "GetAll" => return Some(Answer::All(wants())),
        _ => return None,
    }
    Some(Answer::Done)
}

// which program a field is in, and its text before anything is typed
fn wants() -> HashMap<&'static str, Value<'static>> {
    ["FocusId", "ActiveSurroundingText"].into_iter().map(|name| (name, Value::from(true))).collect()
}

// of an IBusText
fn words<'a>(text: &'a Value) -> Option<&'a str> {
    let text: &Structure = text.downcast_ref().ok()?;
    text.fields().get(2)?.downcast_ref().ok()
}

fn tell(bus: &Connection, says: Vec<(u32, Say)>) -> zbus::Result<()> {
    for (engine, say) in says {
        let signal = |name: &str| Message::signal(format!("{ENGINES}{engine}"), ENGINE, name.to_owned());
        let send = |message: zbus::Result<Message>| message.and_then(|m| bus.send(&m));
        match say {
            Say::Commit(letters) => send(signal("CommitText")?.build(&(text(&letters, false),)))?,
            Say::Composition(letters, cursor) => {
                // 1: whoever takes it off the field puts it into the text
                let there = !letters.is_empty();
                let body = (text(&letters, true), cursor, there, u32::from(there));
                send(signal("UpdatePreeditText")?.build(&body))?;
            }
            Say::Above(words) => {
                send(signal("UpdateAuxiliaryText")?.build(&(text(&words, false), !words.is_empty())))?;
            }
            Say::List(list) => {
                let there = list.is_some();
                send(signal("UpdateLookupTable")?.build(&(table(&list.unwrap_or_default()), there)))?;
            }
            Say::Menu { chinese, lines } => {
                send(signal("RegisterProperties")?.build(&(menu(chinese, &lines),)))?;
            }
            Say::Key(sym, code) => {
                for released in [0u32, 1 << 30] {
                    send(signal("ForwardKeyEvent")?.build(&(sym, code, released)))?;
                }
            }
        }
    }
    Ok(())
}

type Attached = HashMap<String, OwnedValue>;

fn text(words: &str, underlined: bool) -> Value<'static> {
    const UNDERLINE: u32 = 1;
    const SINGLE: u32 = 1;
    let end = words.chars().count() as u32;
    let line = || Value::from(("IBusAttribute", Attached::new(), UNDERLINE, SINGLE, 0u32, end));
    let marks: Vec<Value> = (underlined && end > 0).then(line).into_iter().collect();
    // in a tuple it is a variant by that
    let marks = Value::from(("IBusAttrList", Attached::new(), marks));
    Value::from(("IBusText", Attached::new(), words.to_owned(), marks))
}

// IBus parts what it is given into pages, and has buttons for them where there are several: the page that is shown is
// put among empty ones.
fn table(list: &List) -> Value<'static> {
    let size = list.words.len();
    let all = |words: &[String]| words.iter().map(|w| text(w, false)).collect::<Vec<_>>();
    let mut words = all(&vec![String::new(); if list.previous { size } else { 0 }]);
    let first = words.len() as u32;
    words.extend(all(&list.words));
    words.extend(list.next.then(|| text("", false)));
    let at = first + list.highlighted.unwrap_or(0);
    let (round, lies, stands) = (false, 0i32, 1i32);
    let way = if list.vertical { stands } else { lies };
    let size = size.max(1) as u32;
    let head = ("IBusLookupTable", Attached::new(), size, at, list.highlighted.is_some(), round, way);
    let (name, attached, size, at, shown, round, way) = head;
    Value::from((name, attached, size, at, shown, round, way, words, all(&list.labels)))
}

fn menu(chinese: bool, lines: &[MenuLine]) -> Value<'static> {
    let (sign, mode) = if chinese { ("中", "中文") } else { ("英", "英文") };
    let mut all = vec![line(MODE, NORMAL, mode, false, sign)];
    if !lines.is_empty() {
        all.push(line("youmo", PARTS, "", false, ""));
    }
    for (at, l) in lines.iter().enumerate() {
        let kind = match l {
            _ if l.id.is_empty() => PARTS,
            _ if l.one_of => ONE_OF,
            _ if l.checked => ON_OR_OFF,
            _ => NORMAL,
        };
        let own = if l.id.is_empty() { format!("youmo-{at}") } else { l.id.clone() };
        all.push(line(&own, kind, &l.label, l.checked, ""));
    }
    Value::from(("IBusPropList", Attached::new(), all))
}

const NORMAL: u32 = 0;
const ON_OR_OFF: u32 = 1;
const ONE_OF: u32 = 2;
const PARTS: u32 = 4;

fn line(id: &str, kind: u32, label: &str, on: bool, sign: &str) -> Value<'static> {
    let none = Value::from(("IBusPropList", Attached::new(), Vec::<Value>::new()));
    let text = |words: &str| text(words, false);
    let (label, tip, sign) = (text(label), text(""), text(sign));
    let (icon, sensitive, visible) = (String::new(), true, true);
    let state = u32::from(on);
    let id = id.to_owned();
    Value::from(("IBusProperty", Attached::new(), id, kind, label, icon, tip, sensitive, visible, state, none, sign))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::toy;
    use std::os::unix::net::UnixStream;
    use zbus::blocking::connection::Builder;

    // IBus's side, with an engine made
    struct Daemon {
        bus: Connection,
        heard: Receiver<Message>,
        engine: String,
    }

    impl Daemon {
        fn new() -> Daemon {
            let (ours, theirs) = UnixStream::pair().unwrap();
            std::thread::spawn(move || {
                let bus = Builder::async_io_unix_stream(theirs).p2p().build().unwrap();
                let (shell, _) = toy::shell(true);
                serve(&bus, shell, || Ok(())).unwrap();
            });
            let serves = Builder::async_io_unix_stream(ours).server(zbus::Guid::generate()).unwrap().p2p();
            let bus = serves.method_timeout(Duration::from_secs(20)).build().unwrap();
            let (to, heard) = channel();
            let all = MessageIterator::from(&bus);
            std::thread::spawn(move || all.map_while(Result::ok).try_for_each(|m| to.send(m)));
            let mut daemon = Daemon { bus, heard, engine: FACTORY.into() };
            let made = daemon.call("CreateEngine", &OURS).unwrap();
            daemon.engine = made.body().deserialize::<zbus::zvariant::ObjectPath>().unwrap().to_string();
            daemon
        }

        fn call<B>(&self, what: &str, body: &B) -> zbus::Result<Message>
        where
            B: zbus::export::serde::Serialize + zbus::zvariant::DynamicType,
        {
            self.bus.call_method(None::<&str>, &*self.engine, None::<&str>, what, body)
        }

        // whether it was taken, and each signal told by then, as its name and its values
        fn key(&self, sym: char) -> (bool, Vec<(String, String)>) {
            let taken = self.call("ProcessKeyEvent", &(sym as u32, 0u32, 0u32)).unwrap();
            let said = self.till(&taken).into_iter().map(|m| {
                let name = m.header().member().unwrap().to_string();
                (name, m.body().deserialize::<Structure>().unwrap().to_string())
            });
            (taken.body().deserialize().unwrap(), said.collect())
        }

        // the signals before that answer, which `heard` may have later than the call has it
        fn till(&self, answer: &Message) -> Vec<Message> {
            let mut said = Vec::new();
            loop {
                let m = self.heard.recv_timeout(Duration::from_secs(5)).unwrap();
                if m.message_type() == Type::Signal {
                    // IBus reads another type as nothing, or as noughts
                    let wanted = match m.header().member().unwrap().as_str() {
                        "CommitText" | "RegisterProperties" => "v",
                        "UpdatePreeditText" => "vubu",
                        "UpdateAuxiliaryText" | "UpdateLookupTable" => "vb",
                        "ForwardKeyEvent" => "uuu",
                        other => panic!("{other}"),
                    };
                    assert_eq!(m.body().signature().to_string_no_parens(), wanted, "{m:?}");
                    said.push(m);
                } else if m.primary_header().serial_num() == answer.primary_header().serial_num() {
                    return said;
                }
            }
        }
    }

    #[test]
    fn a_word_is_typed_over_d_bus_and_what_a_key_did_is_told_before_whose_it_is() {
        let ibus = Daemon::new();
        ibus.call("FocusInId", &("/org/freedesktop/IBus/InputContext_3", "gtk3-im:gedit")).unwrap();
        let kind = |of: (u32, u32)| ibus.call("Set", &(ENGINE, "ContentType", Value::from(of)));
        kind((0, 0)).unwrap();
        let (taken, said) = ibus.key('n');
        let names = |said: &[(String, String)]| said.iter().map(|s| s.0.clone()).collect::<Vec<_>>();
        let shown = names(&said);
        assert!(taken && shown.ends_with(&["UpdatePreeditText".into(), "UpdateLookupTable".into()]), "{said:?}");
        let (_, said) = ibus.key(' ');
        assert_eq!(names(&said), ["CommitText", "UpdatePreeditText", "UpdateLookupTable"]);
        assert!(said[0].1.contains("你"), "{said:?}");
        let (_, said) = ibus.key('"');
        assert_eq!(names(&said), ["CommitText", "ForwardKeyEvent", "ForwardKeyEvent"]);
        kind((8, 0)).unwrap();
        assert_eq!(ibus.key('n'), (false, Vec::new()), "a password's");
        assert!(ibus.call("NoSuchCall", &()).is_err());
    }

    #[test]
    fn another_program_on_the_bus_is_refused_and_makes_no_ordinary_field_of_a_passwords() {
        let ibus = Daemon::new();
        ibus.call("FocusInId", &("/org/freedesktop/IBus/InputContext_3", "gtk3-im:gedit")).unwrap();
        ibus.call("Set", &(ENGINE, "ContentType", Value::from((8u32, 0u32)))).unwrap();
        // as IBus passes it on
        let kind = (ENGINE, "ContentType", Value::from((0u32, 0u32)));
        let refused =
            ibus.bus.call_method(Some("io.github.sraw.youmo.IBus"), &*ibus.engine, None::<&str>, "Set", &kind);
        assert!(refused.is_err_and(|e| e.to_string().contains("AccessDenied")));
        let (taken, said) = ibus.key('n');
        assert!(!taken && !said.iter().any(|s| s.0 == "UpdatePreeditText"), "{said:?}");
    }

    #[test]
    fn what_a_slow_engine_answers_goes_in_nowhere_once_the_field_is_left_or_the_letters_were_put_in() {
        let ibus = Daemon::new();
        let field = ("/org/freedesktop/IBus/InputContext_3", "gtk3-im:gedit");
        let told = |keys: &str, then: &str| {
            ibus.till(&ibus.call("FocusInId", &field).unwrap());
            // the last of them is answered late
            let (last, first) = keys.as_bytes().split_last().unwrap();
            first.iter().for_each(|k| _ = ibus.key(char::from(*k)));
            let call = |what: &str| Message::method_call(&*ibus.engine, what.to_owned()).unwrap();
            ibus.bus.send(&call("ProcessKeyEvent").build(&(u32::from(*last), 0u32, 0u32)).unwrap()).unwrap();
            let secret = (ENGINE, "ContentType", Value::from((8u32, 0u32)));
            let then = if then == "Set" { call(then).build(&secret) } else { call(then).build(&()) };
            ibus.bus.send(&then.unwrap()).unwrap();
            ibus.till(&ibus.call("Ping", &()).unwrap())
                .iter()
                .map(|m| m.header().member().unwrap().to_string())
                .filter(|n| n != "RegisterProperties")
                .collect::<Vec<_>>()
        };
        assert_eq!(told("niz", "FocusOut"), [""; 0]);
        assert_eq!(told("niz", "Reset"), ["UpdateLookupTable"]);
        assert_eq!(told("niz", "Enable"), ["CommitText", "UpdatePreeditText", "UpdateLookupTable"]);
        // no letters were on show: a mark goes in all the same
        assert_eq!(told("z", "Reset"), ["CommitText"]);
        assert_eq!(told("z", "FocusOut"), [""; 0]);
        // a letter begun as IBus cleared the field: nobody would take it off again
        assert_eq!(told("y", "Enable"), ["UpdatePreeditText", "UpdateLookupTable"]);
        ibus.key(' ');
        assert!(!told("y", "Reset").contains(&"UpdatePreeditText".into()));
        // the field is a password's by then
        assert_eq!(told("z", "Set"), [""; 0]);
        let ordinary = || ibus.call("Set", &(ENGINE, "ContentType", Value::from((0u32, 0u32)))).unwrap();
        ordinary();
        // and what was on show there goes
        assert_eq!(told("niz", "Set"), ["UpdatePreeditText", "UpdateLookupTable"]);
        ordinary();
        assert_eq!(told("niy", "Set"), ["UpdatePreeditText", "UpdateLookupTable"]);
    }

    #[test]
    fn what_is_sent_reads_as_ibuss_own_library_writes_it() {
        let of = |v: Value| v.value_signature().to_string();
        assert_eq!(of(text("你", true)), "(sa{sv}sv)");
        assert_eq!(of(table(&List::default())), "(sa{sv}uubbiavav)");
        assert_eq!(of(menu(true, &[])), "(sa{sv}av)");
        assert_eq!(of(line("a", NORMAL, "b", false, "")), "(sa{sv}suvsvbbuvv)");
        assert_eq!(words(&text("你好", true)), Some("你好"));
        // a variant with only a variant in it has the same signature, and ends IBus
        let list = List { words: vec!["你".into()], labels: vec!["1".into()], ..List::default() };
        let menu = menu(true, &[MenuLine { label: "设置".into(), ..MenuLine::default() }]);
        for sent in [text("你好", true), table(&list), menu] {
            let message = Message::signal("/a", "a.a", "A").unwrap().build(&(sent,)).unwrap();
            assert!(!message.body().data().windows(3).any(|w| w == b"\x01v\0"), "{message:?}");
        }
    }

    #[test]
    fn a_page_in_the_middle_is_put_among_empty_ones() {
        let word = |w: &str| w.to_owned();
        let list = List {
            words: vec![word("甲"), word("乙")],
            labels: vec![word("1"), word("2")],
            highlighted: Some(1),
            previous: true,
            next: true,
            vertical: true,
        };
        let fields = |list: &List| {
            let table = table(list);
            let table: &Structure = table.downcast_ref().unwrap();
            let number = |at: usize| -> u32 { table.fields()[at].downcast_ref().unwrap() };
            let words: Vec<Value> = table.fields()[7].try_clone().unwrap().try_into().unwrap();
            (number(2), number(3), words.iter().map(|w| super::words(w).unwrap().to_owned()).collect::<Vec<_>>())
        };
        assert_eq!(fields(&list), (2, 3, ["", "", "甲", "乙", ""].map(word).to_vec()));
        let only = List { previous: false, next: false, highlighted: None, ..list };
        assert_eq!(fields(&only), (2, 0, vec![word("甲"), word("乙")]));
    }
}
