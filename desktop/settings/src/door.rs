//! The engine's process, asked over its management socket. This program opens no engine and writes nothing of the user's.

use serde_json::{Value as Json, json};
use std::path::PathBuf;
use std::sync::{Mutex, PoisonError};
use youmo_desk_socket::admin::{self, Fault, Start as Came};
use youmo_desk_socket::stream::Socket;
use youmo_desk_socket::watch::Own;
use youmo_wire::link::FOREVER;
use youmo_wire::long;

const SEND_MS: u64 = 5_000;

/// What starts the engine's process; false: it runs already. Err: why it cannot be, in the engine's way of saying what is
/// wrong.
pub type Start = Box<dyn Fn() -> Result<bool, Json> + Send + Sync>;

pub struct Door {
    data: PathBuf,
    run: PathBuf,
    version: &'static str,
    own: Own,
    start: Start,
    held: Mutex<Option<Socket>>,
}

impl Door {
    /// `data`: the user's folder; `run`: where the sockets are; `version`: the engine's, which is this program's.
    pub fn new(data: PathBuf, run: PathBuf, version: &'static str, own: Own, start: Start) -> Door {
        Door {
            data,
            run,
            version,
            own,
            start,
            held: Mutex::new(None),
        }
    }

    /// The answer to `ask`; `{"error": "no_process"}`, or what [Start] said, where there is no engine to ask, `mute`
    /// where its process runs without one, `lost` where it ended before it answered.
    pub fn ask(&self, ask: &Json) -> Json {
        let message = ask.to_string();
        let mut held = self.held.lock().unwrap_or_else(PoisonError::into_inner);
        // one kept from before may be of an engine that is gone, as the sending tells
        let sent = |s: &mut Socket| long::send(s, message.as_bytes(), SEND_MS);
        if held.as_mut().and_then(sent).is_none() {
            *held = match self.connect() {
                Ok(socket) => Some(socket),
                Err(why) => return why,
            };
            if held.as_mut().and_then(sent).is_none() {
                *held = None;
                return json!({"error": "lost"});
            }
        }
        let answer = held.as_mut().and_then(|s| long::receive(s, FOREVER));
        answer
            .and_then(|a| serde_json::from_slice(&a).ok())
            .unwrap_or_else(|| {
                *held = None;
                json!({"error": "lost"})
            })
    }

    fn connect(&self) -> Result<Socket, Json> {
        let why = Mutex::new(None);
        let start = || match (self.start)() {
            Ok(true) => Came::Done,
            Ok(false) => Came::Runs,
            Err(e) => {
                *why.lock().unwrap_or_else(PoisonError::into_inner) = Some(e);
                Came::Cannot
            }
        };
        let came = admin::connect(&self.run, &self.data, self.version, &self.own, start);
        came.map_err(|fault| {
            let why = why.into_inner().unwrap_or_else(PoisonError::into_inner);
            match fault {
                Fault::Replaced => json!({"error": "replaced"}),
                Fault::Mute => json!({"error": "mute"}),
                Fault::Unstarted | Fault::None => {
                    why.unwrap_or_else(|| json!({"error": "no_process"}))
                }
            }
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::io::{Read, Write};
    use std::net::Shutdown;
    use std::os::unix::net::{UnixListener, UnixStream};
    use std::path::Path;
    use std::sync::Arc;
    use std::sync::atomic::{AtomicU32, Ordering};
    use std::thread::JoinHandle;
    use youmo_desk_socket::folder::{self, ADMIN};

    const DIES_AT: &str = "words.file";

    type Came = Arc<Mutex<Vec<(UnixStream, JoinHandle<()>)>>>;

    // an engine's socket, and those that came over it
    struct Engine {
        run: PathBuf,
        came: Came,
    }

    impl Engine {
        fn new(run: &Path) -> Engine {
            let door = UnixListener::bind(run.join(ADMIN)).unwrap();
            let came = Came::default();
            let (all, at) = (came.clone(), run.to_owned());
            std::thread::spawn(move || {
                for one in door.incoming() {
                    let one = one.unwrap();
                    let held = one.try_clone().unwrap();
                    let engine = Engine {
                        run: at.clone(),
                        came: all.clone(),
                    };
                    let answering = std::thread::spawn(move || answers(one, &engine));
                    all.lock().unwrap().push((held, answering));
                }
            });
            Engine {
                run: run.to_owned(),
                came,
            }
        }

        // as its process ends
        fn dies(&self) {
            fs::remove_file(self.run.join(ADMIN)).unwrap();
            let came = std::mem::take(&mut *self.came.lock().unwrap());
            for (one, answering) in came {
                let _ = one.shutdown(Shutdown::Both);
                // both of its ends here are closed then, as a process that ended has none open
                drop(one);
                if answering.thread().id() != std::thread::current().id() {
                    answering.join().unwrap();
                }
            }
        }
    }

    fn answers(mut one: UnixStream, engine: &Engine) {
        let mut head = [0; 5];
        while one.read_exact(&mut head).is_ok() {
            let long = u32::from_le_bytes(head[..4].try_into().unwrap()) as usize - 1;
            let mut ask = vec![0; long];
            one.read_exact(&mut ask).unwrap();
            let ask: Json = serde_json::from_slice(&ask).unwrap();
            if ask["do"] == DIES_AT {
                return engine.dies();
            }
            let said = json!({"version": "1", "asked": ask["do"]}).to_string();
            let long = u32::try_from(said.len() + 1).unwrap().to_le_bytes();
            one.write_all(&[&long[..], &[0], said.as_bytes()].concat())
                .unwrap();
        }
    }

    struct Place {
        root: PathBuf,
        door: Door,
        started: Arc<AtomicU32>,
    }

    impl Place {
        fn new(name: &str) -> Place {
            // a socket's path is short
            let root = PathBuf::from(format!("/tmp/youmo-door-{name}-{}", std::process::id()));
            let _ = fs::remove_dir_all(&root);
            let (data, run) = (root.join("data"), root.join("run"));
            folder::keep(&data).unwrap();
            folder::make(&run).unwrap();
            fs::write(root.join("program"), "1").unwrap();
            let own = Own::of(root.join("program")).unwrap();
            let started = Arc::new(AtomicU32::new(0));
            let (at, times) = (run.clone(), started.clone());
            let start: Start = Box::new(move || {
                times.fetch_add(1, Ordering::AcqRel);
                Engine::new(&at);
                Ok(true)
            });
            let door = Door::new(data, run, "1", own, start);
            Place {
                root,
                door,
                started,
            }
        }

        fn ask(&self, what: &str) -> Json {
            let said = self.door.ask(&json!({"do": what}));
            said.get("error").unwrap_or(&said["asked"]).clone()
        }

        fn started(&self) -> u32 {
            self.started.load(Ordering::Acquire)
        }
    }

    impl Drop for Place {
        fn drop(&mut self) {
            let _ = fs::remove_dir_all(&self.root);
        }
    }

    #[test]
    fn an_engine_gone_since_the_last_question_is_started_again_for_the_next() {
        let place = Place::new("again");
        let engine = Engine::new(&place.root.join("run"));
        assert_eq!((place.ask("state"), place.started()), (json!("state"), 0));
        engine.dies();
        assert_eq!(
            (place.ask("settings"), place.started()),
            (json!("settings"), 1)
        );
        assert_eq!(
            (place.ask("state"), place.started()),
            (json!("state"), 1),
            "the same one"
        );
    }

    #[test]
    fn a_question_its_engine_did_not_live_to_answer_is_lost_and_the_next_is_not() {
        let place = Place::new("lost");
        assert_eq!(place.ask("state"), "state");
        assert_eq!(place.ask(DIES_AT), "lost");
        assert_eq!((place.ask("state"), place.started()), (json!("state"), 2));
    }

    #[test]
    fn a_program_replaced_says_so_once_it_needs_another_engine_and_starts_none() {
        let place = Place::new("replaced");
        let engine = Engine::new(&place.root.join("run"));
        assert_eq!(place.ask("state"), "state");
        // held, so that its number is not the next file's
        let _old = fs::File::open(place.root.join("program")).unwrap();
        fs::write(place.root.join("new"), "2").unwrap();
        fs::rename(place.root.join("new"), place.root.join("program")).unwrap();
        assert_eq!(
            place.ask("state"),
            "state",
            "the engine there still answers"
        );
        engine.dies();
        assert_eq!(
            (place.ask("state"), place.started()),
            (json!("replaced"), 0)
        );
    }
}
