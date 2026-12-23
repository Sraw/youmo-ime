//! A shell's [Ports]: dials on a thread of its own, as a key never waits for a connection.

use crate::folder::TYPING;
use crate::stream::Socket;
use crate::system::now_ms;
use std::path::PathBuf;
use std::sync::Arc;
use std::sync::mpsc::{Receiver, TryRecvError, channel};
use std::time::Duration;
use youmo_wire::link::{HELLO_MS, Pipe, Ports, Welcome, greet};

// between looks for the socket of an engine that is starting
const LOOKS: Duration = Duration::from_millis(50);

type Coming<P> = Receiver<(Option<(P, Welcome)>, bool)>;

pub struct Dialler<P> {
    client: u64,
    version: String,
    connect: Arc<dyn Fn() -> Option<P> + Send + Sync>,
    coming: Option<Coming<P>>,
    refused: bool,
}

impl<P: Pipe + Send + 'static> Dialler<P> {
    /// `client`: a number no other shell has ([Request::Hello](youmo_wire::message::Request::Hello)). `connect`: makes a
    /// connection ([to_engine], [crate::inside]).
    pub fn new(client: u64, version: &str, connect: impl Fn() -> Option<P> + Send + Sync + 'static) -> Dialler<P> {
        Dialler { client, version: version.to_owned(), connect: Arc::new(connect), coming: None, refused: false }
    }
}

impl<P: Pipe + Send + 'static> Ports for Dialler<P> {
    type Pipe = P;

    fn now_ms(&self) -> u64 {
        now_ms()
    }

    fn dial(&mut self, seq: u64) {
        let (to, coming) = channel();
        let (connect, client, version) = (self.connect.clone(), self.client, self.version.clone());
        self.coming = Some(coming);
        // where no thread starts, what it was given goes, and that is a dial that came to nothing
        let _ = std::thread::Builder::new().spawn(move || {
            let up = connect().and_then(|mut pipe| Some((greet(&mut pipe, client, seq, &version)?, pipe)));
            let refused = matches!(up, Some((Err(_), _)));
            let _ = to.send((up.and_then(|(said, pipe)| Some((pipe, said.ok()?))), refused));
        });
    }

    fn dialled(&mut self) -> Option<Option<(P, Welcome)>> {
        let (up, refused) = match self.coming.as_ref()?.try_recv() {
            Ok(done) => done,
            Err(TryRecvError::Empty) => return None,
            Err(TryRecvError::Disconnected) => (None, false),
        };
        (self.coming, self.refused) = (None, refused);
        Some(up)
    }

    fn refused(&self) -> bool {
        self.refused
    }
}

/// Connects to the engine whose sockets are in `run`, or to the one that has the folder `data`, `start`ing it where none
/// listens. `start` may be called while one is starting: of two engines one stays.
pub fn to_engine(
    run: PathBuf,
    data: PathBuf,
    start: impl Fn() + Send + Sync + 'static,
) -> impl Fn() -> Option<Socket> + Send + Sync {
    move || {
        if let Ok(socket) = Socket::reach(&run, &data, TYPING) {
            return Some(socket);
        }
        start();
        let until = now_ms() + HELLO_MS;
        while now_ms() < until {
            std::thread::sleep(LOOKS);
            if let Ok(socket) = Socket::reach(&run, &data, TYPING) {
                return Some(socket);
            }
        }
        None
    }
}
