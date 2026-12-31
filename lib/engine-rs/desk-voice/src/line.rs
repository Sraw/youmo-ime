//! The lines between the engine and the process that listens: JSON, as what is said may hold anything.

use serde_json::{Value, json};
use youmo_voice::end::Mode;
use youmo_voice::quiet::Sensitivity;

/// How a talk is written, by the settings and the field.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Manner {
    pub end: Mode,
    /// A search, an address: no end mark.
    pub line: bool,
    pub marks_as_spaces: bool,
    pub units: bool,
    pub sensitivity: Sensitivity,
    /// What was learned is listened for, not the added words alone.
    pub habits: bool,
}

impl Default for Manner {
    fn default() -> Manner {
        let sensitivity = Sensitivity::Normal;
        Manner { end: Mode::Auto, line: false, marks_as_spaces: false, units: false, sensitivity, habits: true }
    }
}

impl Manner {
    fn line(&self) -> String {
        json!({ "end": self.end.name(), "line": self.line, "spaces": self.marks_as_spaces, "units": self.units, "sensitivity": self.sensitivity.name(), "habits": self.habits }).to_string()
    }

    fn read(line: &str) -> Option<Manner> {
        let v: Value = serde_json::from_str(line).ok()?;
        let is = |key: &str| v.get(key).and_then(Value::as_bool);
        Some(Manner {
            end: Mode::by_name(v.get("end")?.as_str()?),
            line: is("line")?,
            marks_as_spaces: is("spaces")?,
            units: is("units")?,
            sensitivity: Sensitivity::by_name(v.get("sensitivity")?.as_str()?),
            habits: is("habits")?,
        })
    }
}

/// The engine's.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Order {
    /// Listen, as talk of this number: what it says carries it.
    Begin(u32, Manner),
    /// The text service asked: the user is there still.
    Asked,
    /// Listen no more, and tell what is still to be recognized.
    Lift,
    /// Listen no more; nothing is to be told.
    Stop,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Said {
    /// To each [Order::Asked]: it hangs where this does not come.
    Here,
    /// The microphone was opened, or closed.
    Mic(bool),
    /// What it does, for the user.
    Status(String),
    /// The words that may still change, all of them each time.
    Tail(String),
    /// Words for good, those of the tail before them.
    Piece(String),
    /// The talk is over; what the user is told of it, if anything.
    Over(String),
}

impl Order {
    pub fn line(self) -> String {
        match self {
            Order::Begin(talk, manner) => format!("begin {talk} {}", manner.line()),
            Order::Asked => "asked".into(),
            Order::Lift => "lift".into(),
            Order::Stop => "stop".into(),
        }
    }

    pub fn read(line: &str) -> Option<Order> {
        Some(match line {
            "asked" => Order::Asked,
            "lift" => Order::Lift,
            "stop" => Order::Stop,
            _ => {
                let (talk, manner) = line.strip_prefix("begin ")?.split_once(' ')?;
                Order::Begin(talk.parse().ok()?, Manner::read(manner)?)
            }
        })
    }
}

impl Said {
    pub fn line(&self, talk: u32) -> String {
        let (key, value) = match self {
            Said::Here => ("here", json!(true)),
            Said::Mic(on) => ("mic", json!(on)),
            Said::Status(s) => ("status", json!(s)),
            Said::Tail(s) => ("tail", json!(s)),
            Said::Piece(s) => ("piece", json!(s)),
            Said::Over(s) => ("over", json!(s)),
        };
        json!({ "talk": talk, key: value }).to_string()
    }

    /// With the talk's number.
    pub fn read(line: &str) -> Option<(u32, Said)> {
        let v: Value = serde_json::from_str(line).ok()?;
        let talk = u32::try_from(v.get("talk")?.as_u64()?).ok()?;
        let text = |key: &str| v.get(key).and_then(Value::as_str).map(str::to_owned);
        if v.get("here").is_some() {
            return Some((talk, Said::Here));
        }
        let said = match v.get("mic") {
            Some(on) => Said::Mic(on.as_bool()?),
            None => text("status")
                .map(Said::Status)
                .or_else(|| text("tail").map(Said::Tail))
                .or_else(|| text("piece").map(Said::Piece))
                .or_else(|| text("over").map(Said::Over))?,
        };
        Some((talk, said))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_line_reads_back_and_another_is_none() {
        let manner = Manner {
            end: Mode::Drop,
            line: true,
            marks_as_spaces: true,
            units: true,
            sensitivity: Sensitivity::Higher,
            habits: false,
        };
        for order in
            [Order::Begin(7, manner), Order::Begin(8, Manner::default()), Order::Asked, Order::Lift, Order::Stop]
        {
            assert_eq!(Order::read(&order.line()), Some(order));
        }
        assert_eq!((Order::read("begin"), Order::read("begin 1 x"), Order::read("")), (None, None, None));
        let text = || "say \"hi\"\n你好".to_owned();
        for said in [
            Said::Here,
            Said::Mic(true),
            Said::Status(text()),
            Said::Tail(text()),
            Said::Piece(text()),
            Said::Over(String::new()),
        ] {
            let line = said.line(3);
            assert!(!line.contains('\n'), "{line}");
            assert_eq!(Said::read(&line), Some((3, said)));
        }
        assert_eq!((Said::read("{}"), Said::read("{\"talk\":1}"), Said::read("x")), (None, None, None));
    }
}
