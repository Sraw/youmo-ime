//! What a framework's side types through. It types for every program, so a panic stops here: another door is opened in
//! the place of the one that broke, and after a few of them every key is the program's.

use crate::door::{Door, Told};
use crate::starts::Starts;
use std::hash::{BuildHasher, RandomState};
use std::panic::{AssertUnwindSafe, catch_unwind};
use youmo_desk_socket::dial::{Dialler, to_engine};
use youmo_desk_socket::folder;
use youmo_desk_socket::stream::Socket;
use youmo_linux_common::ended;
use youmo_wire::link::Ports;
use youmo_wire::message::Field;

// doors opened in all
pub(crate) const DOORS: u32 = 3;
pub(crate) const BROKEN: &str = "打不了中文：幽默输入法的插件出错了，请注销再登录";

pub struct Doors<P: Ports> {
    ports: Box<dyn Fn(&Starts) -> P>,
    starts: Starts,
    // None: too many panicked
    door: Option<Door<P>>,
    opened: u32,
    // the one typed in now, for the next door
    field: Option<(u32, Field)>,
    // of there being no door
    told: Told,
}

impl<P: Ports> Doors<P> {
    pub fn new(ports: impl Fn(&Starts) -> P + 'static) -> Doors<P> {
        let starts = Starts::default();
        // the user has just turned to it
        starts.want(false);
        let door = catch_unwind(AssertUnwindSafe(|| Door::new(ports(&starts), starts.clone()))).ok();
        Doors { ports: Box::new(ports), starts, door, opened: 1, field: None, told: Told::default() }
    }

    pub fn with<T>(&mut self, none: T, act: impl FnOnce(&mut Door<P>) -> T) -> T {
        let Some(mut door) = self.door.take() else { return none };
        match catch_unwind(AssertUnwindSafe(|| (act(&mut door), door))) {
            Ok((done, door)) => {
                self.door = Some(door);
                done
            }
            Err(_) => {
                if self.opened < DOORS {
                    self.opened += 1;
                    let (ports, starts, field) = (&self.ports, self.starts.clone(), self.field);
                    let another = AssertUnwindSafe(|| Door::after(ports(&starts), starts.clone(), field));
                    self.door = catch_unwind(another).ok();
                }
                none
            }
        }
    }

    pub fn field(&self) -> Option<(u32, Field)> {
        self.field
    }

    /// [Door::focus]
    pub fn focus(&mut self, context: u32, field: Field) -> bool {
        if let Some((left, _)) = self.field.replace((context, field)).filter(|f| f.0 != context) {
            self.told.left(left);
        }
        self.with(false, |d| d.focus(context, field))
    }

    pub fn left(&mut self, context: u32) {
        self.field.take_if(|f| f.0 == context);
        self.told.left(context);
        self.with((), |d| d.left(context));
    }

    /// [Door::trouble]
    pub fn trouble(&mut self, now_ms: u64) -> Option<&'static str> {
        if self.door.is_none() {
            return self.told.says(self.field, true, now_ms).then_some(BROKEN);
        }
        self.with(None, Door::trouble)
    }
}

/// The way to the user's engine; `start` has it started and says whether it is there. It is called on a thread of its
/// own, by no more than one at once.
pub fn ports(start: impl Fn() -> bool + Send + Sync + 'static, starts: &Starts) -> Dialler<Socket> {
    let connect: Box<dyn Fn() -> Option<Socket> + Send + Sync> = match (folder::runtime(), youmo_linux_common::data()) {
        (Ok(run), Some(data)) => {
            let (starts, there) = (starts.clone(), run.clone());
            let start = move || {
                ended::forget(&there);
                start()
            };
            let there = run.clone();
            Box::new(to_engine(run, data, move || starts.try_one(&start, || ended::told(&there))))
        }
        _ => {
            starts.nowhere();
            Box::new(|| None)
        }
    };
    // no other shell has the same
    let client = RandomState::new().hash_one(std::process::id());
    Dialler::new(client, env!("CARGO_PKG_VERSION"), connect)
}

#[cfg(test)]
mod tests {
    use super::*;
    use youmo_wire::message::Program;

    #[test]
    fn a_door_that_panicked_is_followed_by_another_and_then_the_user_is_told() {
        let mut doors = Doors::new(|starts| ports(|| false, starts));
        let field = |of| Field { program: Program::Ordinary, of, ..Field::default() };
        doors.focus(1, field(1));
        for _ in 1..DOORS {
            assert_eq!(doors.with(7, |_| panic!("on purpose")), 7);
            assert_eq!(doors.with(7, |_| 8), 8, "another");
            assert_ne!(doors.trouble(0), Some(BROKEN));
        }
        assert_eq!(doors.with(7, |_| panic!("on purpose")), 7);
        assert_eq!(doors.with(7, |_| 8), 7);
        assert_eq!(doors.trouble(0), Some(BROKEN));
        doors.focus(2, field(2));
        assert_eq!(doors.trouble(0), Some(BROKEN), "in each program");
    }
}
