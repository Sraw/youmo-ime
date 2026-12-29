// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

//! Ink being read and the keys typed beside it, in order (the app's `HandwritingRecognition` and `InkKeys`). No thread
//! is here: the platform runs the recognizer on its own and tells its end on the keyboard's.

use std::collections::VecDeque;

use youmo_engine::handwriting::InkReading;

use crate::handwriting::{InkPad, Read, Stroke};
use crate::hold::BackspaceHold;

/// What the platform is to do next ([InkKeys::turn]).
#[derive(Debug, PartialEq)]
pub enum Step<K> {
    /// Strokes to recognize; [InkKeys::ran] with the end of it.
    Run(Vec<Stroke>),
    /// For the engine.
    Reading { reading: InkReading, piece: i32 },
    /// A key held, to do now ([InkKeys::took] first), or not at all where its keyboard is gone.
    Key(K),
}

/// A key as far as the ink is concerned.
#[derive(Clone, Copy, Debug)]
pub enum InkAction<'a> {
    /// ⌫ came down, typing nothing yet.
    BackspaceDown(&'a BackspaceHold),
    /// ⌫ for the engine; a held one's repeat with its hold.
    Backspace(Option<&'a BackspaceHold>),
    /// Any other key for the engine.
    Engine,
    /// What the engine gets no key of: a text, a layout switch…
    Other,
}

// the pad as a held key was pressed; no piece: it had no stroke
#[derive(Clone, Copy, Debug)]
struct Pressed {
    piece: Option<i32>,
    strokes: usize,
}

#[derive(Debug)]
enum Job<K> {
    Read(Read),
    Key { key: K, since: i32, pressed: Pressed },
}

/// One pad's reads, one at a time, and the keys (`K`, the platform's) pressed meanwhile: a key goes in after the
/// readings before it, and not at all if another input started meanwhile. A newer read of a piece makes its waiting
/// ones stale; an earlier piece's last read is not (it is what that piece commits). Backspace takes the pad's last
/// stroke back while it has one; a key for the engine commits the piece.
///
/// After any call that may have queued something or ended a run, the platform does [InkKeys::turn]'s steps till there is
/// none; not from within a step.
#[derive(Debug)]
pub struct InkKeys<K> {
    /// The recognizer is there or may yet load; without it no read is queued, so it holds no key.
    pub loadable: bool,
    /// The latest piece the engine ended, whose reads are dropped; the pad is told by itself ([InkPad::ended]).
    pub ended: i32,
    jobs: VecDeque<Job<K>>,
    // the piece being read
    running: Option<i32>,
    ran: Option<(i32, InkReading)>,
    // the step given last is being done: a key pressed from within it waits its turn
    doing: bool,
    // pieces before were another input's
    since: i32,
    // set while a held key is done
    commits: Option<Pressed>,
}

impl<K> InkKeys<K> {
    pub fn new(pad: &InkPad) -> Self {
        InkKeys {
            loadable: true,
            ended: -1,
            jobs: VecDeque::new(),
            running: None,
            ran: None,
            doing: false,
            since: pad.piece(),
            commits: None,
        }
    }

    /// Another input started.
    pub fn restart(&mut self, pad: &mut InkPad) {
        wipe(pad);
        self.since = pad.piece();
    }

    /// The same field's input restarting: the ink stays and goes on as another piece, what was asked of it too; the
    /// numbers it had and has now. None with no stroke finished, which nothing ends.
    pub fn go_on(&mut self, pad: &mut InkPad) -> Option<(i32, i32)> {
        if pad.finished().is_empty() {
            return None;
        }
        let was = pad.piece();
        pad.renumber();
        let now = pad.piece();
        let renumber = |piece: &mut i32| {
            if *piece == was {
                *piece = now;
            }
        };
        for job in &mut self.jobs {
            match job {
                Job::Read(read) => renumber(&mut read.piece),
                Job::Key { pressed, .. } => pressed.piece.iter_mut().for_each(renumber),
            }
        }
        self.running.iter_mut().for_each(renumber);
        self.ran.iter_mut().for_each(|(piece, _)| renumber(piece));
        self.commits.iter_mut().filter_map(|c| c.piece.as_mut()).for_each(renumber);
        Some((was, now))
    }

    /// What [InkPad::up] asks for.
    pub fn read(&mut self, read: Read) {
        if self.loadable {
            self.jobs.push_back(Job::Read(read));
        }
    }

    /// A key typed now waits.
    pub fn busy(&self) -> bool {
        self.doing || self.running.is_some() || self.ran.is_some() || !self.jobs.is_empty()
    }

    /// The step given last is being done.
    pub fn doing(&self) -> bool {
        self.doing
    }

    /// It is done, [InkKeys::turn] not asked yet.
    pub fn done(&mut self) {
        self.commits = None;
        self.doing = false;
    }

    /// The key back, to do now ([InkKeys::took] first); None: held behind the reads, a [Step::Key] later.
    pub fn press(&mut self, key: K, pad: &InkPad) -> Option<K> {
        if !self.busy() {
            return Some(key);
        }
        // strokes drawn while it waits (a tap's dot taken back and the stroke after) are not the piece it commits
        let strokes = pad.finished().len();
        let pressed = Pressed { piece: (strokes > 0).then(|| pad.piece()), strokes };
        self.jobs.push_back(Job::Key { key, since: self.since, pressed });
        None
    }

    /// What [Step::Run] asked for, None where it failed.
    pub fn ran(&mut self, reading: Option<InkReading>) {
        self.ran = self.running.take().zip(reading);
    }

    /// The next thing to do, the one before done; None: nothing till a run ends or something is queued.
    pub fn turn(&mut self) -> Option<Step<K>> {
        self.done();
        let step = self.next_step();
        self.doing = matches!(step, Some(Step::Reading { .. } | Step::Key(_)));
        step
    }

    fn next_step(&mut self) -> Option<Step<K>> {
        if let Some((piece, reading)) = self.ran.take().filter(|&(piece, _)| piece >= self.since) {
            return Some(Step::Reading { reading, piece });
        }
        if self.running.is_some() {
            return None;
        }
        while let Some(job) = self.jobs.pop_front() {
            match job {
                Job::Read(read) if self.stale(&read) => {}
                Job::Read(Read { strokes, piece, .. }) if !strokes.is_empty() => {
                    self.running = Some(piece);
                    return Some(Step::Run(strokes));
                }
                Job::Read(Read { piece, .. }) if piece >= self.since => {
                    return Some(Step::Reading { reading: InkReading::NONE, piece });
                }
                Job::Key { key, since, pressed } if since == self.since => {
                    self.commits = Some(pressed);
                    return Some(Step::Key(key));
                }
                _ => {}
            }
        }
        None
    }

    fn stale(&self, read: &Read) -> bool {
        // a stroke drawn after a key pressed meanwhile is not of what that key commits: read for the key without it
        let mut till_key = self.jobs.iter().take_while(|j| !matches!(j, Job::Key { .. }));
        read.piece <= self.ended || till_key.any(|j| matches!(j, Job::Read(r) if r.piece == read.piece))
    }

    /// Whether the pad took it, the engine then not told. Asked as a key is done, not as it is pressed: behind a held
    /// key, the strokes it would take back are of the piece that key commits. A key for the engine wipes its strokes
    /// now, not once the engine's end comes back, else a backspace right behind takes back a stroke of what is
    /// committed. A held backspace goes to the engine where the pad had none.
    pub fn took(&mut self, action: InkAction, pad: &mut InkPad, now: i64) -> bool {
        match action {
            // the host does not see the strokes: something typed as its hold begins
            InkAction::BackspaceDown(hold) => {
                if !pad.finished().is_empty() {
                    hold.taken();
                }
                return false;
            }
            InkAction::Other => return false,
            InkAction::Backspace(hold) => {
                if self.takes_back(pad, now) {
                    // something was typed as its hold began, which stops short of the field for it
                    if let Some(hold) = hold {
                        hold.taken();
                    }
                    return true;
                }
            }
            InkAction::Engine => {}
        }
        if self.commits.map_or(!pad.finished().is_empty(), |c| c.piece == Some(pad.piece())) {
            wipe(pad);
        }
        false
    }

    fn takes_back(&mut self, pad: &mut InkPad, now: i64) -> bool {
        if let Some(pressed) = self.commits {
            if pressed.piece != Some(pad.piece()) {
                return false;
            }
            // as pressed: not one drawn while it waited
            if pad.finished().len() > pressed.strokes {
                return true;
            }
        }
        let Some(read) = pad.undo(now) else { return false };
        // timed again from here, else the strokes left end the piece before the one taken back is rewritten
        if read.strokes.is_empty() {
            pad.finish_off();
        } else {
            pad.finish_later(now);
        }
        self.read(read);
        true
    }
}

fn wipe(pad: &mut InkPad) {
    pad.finish_off();
    pad.next();
}
