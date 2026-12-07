//! Kotlin `scene.pet`: a theme's pet.
mod limits;
pub mod machine;
pub mod reader;
pub mod writer;
pub use limits::*;

/// Kotlin `Pet`.
#[derive(Clone, Debug, PartialEq)]
pub struct Pet {
    pub place: Place,
    pub align: Align,
    pub size_dp: f64,
    pub offset_x_dp: f64,
    pub offset_y_dp: f64,
    /// Kotlin's map, in the order it was read.
    pub states: Vec<(Name, PetState)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Place {
    Keyboard,
    BarEnd,
    Above,
}

impl Place {
    pub const ALL: [Place; 3] = [Place::Keyboard, Place::BarEnd, Place::Above];
    pub fn id(self) -> &'static str {
        match self {
            Place::Keyboard => "keyboard",
            Place::BarEnd => "bar-end",
            Place::Above => "above",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Align {
    TopStart,
    TopEnd,
    BottomStart,
    BottomEnd,
}

impl Align {
    pub const ALL: [Align; 4] = [Align::TopStart, Align::TopEnd, Align::BottomStart, Align::BottomEnd];
    pub fn id(self) -> &'static str {
        match self {
            Align::TopStart => "top-start",
            Align::TopEnd => "top-end",
            Align::BottomStart => "bottom-start",
            Align::BottomEnd => "bottom-end",
        }
    }
    pub fn top(self) -> bool {
        matches!(self, Align::TopStart | Align::TopEnd)
    }
    pub fn start(self) -> bool {
        matches!(self, Align::TopStart | Align::BottomStart)
    }
}

impl Pet {
    pub fn idle(&self) -> &PetState {
        self.state(Name::Idle).expect("a pet has an idle state")
    }

    pub fn state(&self, n: Name) -> Option<&PetState> {
        self.states.iter().find(|(k, _)| *k == n).map(|(_, v)| v)
    }

    pub fn with_paths(&self, path: &dyn Fn(&str) -> String) -> Pet {
        let mut p = self.clone();
        for (_, s) in &mut p.states {
            s.sheet = path(&s.sheet);
        }
        p
    }
}

/// Kotlin `PetState`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct PetState {
    pub sheet: String,
    pub frames: i32,
    pub columns: i32,
    pub fps: i32,
    pub looped: bool,
}

impl PetState {
    pub fn rows(&self) -> i32 {
        (self.frames + self.columns - 1) / self.columns
    }
}

/// Kotlin `PetState.Name`, in the order a phone short of memory drops them.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Name {
    Idle,
    Typing,
    Delete,
    Enter,
    Space,
    Sleep,
    Wake,
    Tap,
    Drag,
}

impl Name {
    pub const ALL: [Name; 9] = [
        Name::Idle,
        Name::Typing,
        Name::Delete,
        Name::Enter,
        Name::Space,
        Name::Sleep,
        Name::Wake,
        Name::Tap,
        Name::Drag,
    ];
    pub fn id(self) -> &'static str {
        match self {
            Name::Idle => "idle",
            Name::Typing => "typing",
            Name::Delete => "delete",
            Name::Enter => "enter",
            Name::Space => "space",
            Name::Sleep => "sleep",
            Name::Wake => "wake",
            Name::Tap => "tap",
            Name::Drag => "drag",
        }
    }
    pub fn of(id: &str) -> Option<Name> {
        Self::ALL.into_iter().find(|n| n.id() == id)
    }
}

/// Kotlin `PetTrigger`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trigger {
    Typing,
    Delete,
    Enter,
    Space,
    Tap,
}

impl Trigger {
    pub fn state(self) -> Name {
        match self {
            Trigger::Typing => Name::Typing,
            Trigger::Delete => Name::Delete,
            Trigger::Enter => Name::Enter,
            Trigger::Space => Name::Space,
            Trigger::Tap => Name::Tap,
        }
    }
}
