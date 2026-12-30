//! The process that listens, started with the first talk and again where it is gone.

use std::io::{BufRead, BufReader, Write};
use std::process::{Child, ChildStdin, Command, Stdio};
use std::sync::{Arc, Mutex, PoisonError};

use youmo_desk_voice::line::{Order, Said};

use super::{Listener, Speech};

/// It answers each asking at once: silent this long, it hangs, perhaps with the microphone open.
const HANGS_MS: u64 = 3_000;
/// From the microphone's closing to the last words at the most.
const FINISH_MS: u64 = 15_000;
const FAILED: &str = "语音识别出错";

#[derive(Default)]
struct Heard {
    lines: Vec<(u32, Said)>,
    ended: bool,
}

struct Running {
    child: Child,
    to: ChildStdin,
    heard: Arc<Mutex<Heard>>,
}

impl Drop for Running {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

pub struct Process {
    listener: Listener,
    running: Option<Running>,
    // the talk not over yet
    talk: Option<u32>,
    // since when an asking has no answer, and when the microphone was to close
    unanswered: Option<u64>,
    closing: Option<u64>,
    failed: Vec<(u32, Said)>,
}

impl Process {
    pub fn new(listener: Listener) -> Process {
        Process { listener, running: None, talk: None, unanswered: None, closing: None, failed: Vec::new() }
    }

    fn start(&self) -> Option<Running> {
        let mut command = Command::new(&self.listener.program);
        command.args(&self.listener.args).stdin(Stdio::piped()).stdout(Stdio::piped()).stderr(Stdio::null());
        #[cfg(windows)]
        std::os::windows::process::CommandExt::creation_flags(&mut command, 0x0800_0000);
        let mut child = command.spawn().ok()?;
        let (to, from) = (child.stdin.take()?, child.stdout.take()?);
        let heard = Arc::new(Mutex::new(Heard::default()));
        let writes = heard.clone();
        std::thread::spawn(move || {
            for line in BufReader::new(from).lines() {
                let Some(said) = line.ok().and_then(|l| Said::read(&l)) else { break };
                writes.lock().unwrap_or_else(PoisonError::into_inner).lines.push(said);
            }
            writes.lock().unwrap_or_else(PoisonError::into_inner).ended = true;
        });
        Some(Running { child, to, heard })
    }

    fn write(&mut self, order: Order) -> bool {
        self.running.as_mut().is_some_and(|r| writeln!(r.to, "{}", order.line()).and_then(|()| r.to.flush()).is_ok())
    }

    fn fail(&mut self) {
        self.running = None;
        (self.unanswered, self.closing) = (None, None);
        if let Some(talk) = self.talk.take() {
            self.failed.push((talk, Said::Over(FAILED.into())));
        }
    }
}

impl Speech for Process {
    fn order(&mut self, order: Order, now_ms: u64) {
        match order {
            Order::Begin(talk) => {
                (self.talk, self.unanswered, self.closing) = (Some(talk), None, None);
                // it ends by itself some time after a talk
                if !self.write(order) {
                    self.running = self.start();
                    if !self.write(order) {
                        self.fail();
                    }
                }
                return;
            }
            Order::Asked => {
                self.unanswered.get_or_insert(now_ms);
            }
            Order::Lift => {
                self.closing.get_or_insert(now_ms);
            }
            Order::Stop => (self.talk, self.unanswered, self.closing) = (None, None, None),
            Order::Typed => {}
        }
        if !self.write(order) {
            self.fail();
        }
    }

    fn said(&mut self, now_ms: u64) -> Vec<(u32, Said)> {
        let mut out = std::mem::take(&mut self.failed);
        let Some(running) = &self.running else { return out };
        let (lines, ended) = {
            let mut heard = running.heard.lock().unwrap_or_else(PoisonError::into_inner);
            (std::mem::take(&mut heard.lines), heard.ended)
        };
        for (_, said) in lines.iter().filter(|(talk, _)| Some(*talk) == self.talk) {
            match said {
                Said::Here => self.unanswered = None,
                Said::Mic(false) => {
                    self.closing.get_or_insert(now_ms);
                }
                Said::Over(_) => (self.closing, self.unanswered) = (None, None),
                _ => {}
            }
        }
        if lines.iter().any(|(talk, said)| Some(*talk) == self.talk && matches!(said, Said::Over(_))) {
            self.talk = None;
        }
        out.extend(lines);
        let late = |since: Option<u64>, most: u64| since.is_some_and(|s| now_ms.saturating_sub(s) >= most);
        if ended || late(self.unanswered, HANGS_MS) || late(self.closing, FINISH_MS) {
            self.fail();
            out.append(&mut self.failed);
        }
        out
    }
}
