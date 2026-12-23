//! A message longer than a frame, in as many as it takes: each begins with whether more follow.

use crate::link::Pipe;
use crate::message::MAX_FRAME;

/// The longest.
pub const MOST: usize = 16 << 20;

const PART: usize = MAX_FRAME - 1;

pub fn send(pipe: &mut impl Pipe, message: &[u8], wait_ms: u64) -> Option<()> {
    let parts = message.chunks(PART).count().max(1);
    for (i, part) in message.chunks(PART).chain(message.is_empty().then_some(&[][..])).enumerate() {
        let length = u32::try_from(part.len() + 1).ok()?.to_le_bytes();
        let frame = [&length[..], &[u8::from(i + 1 < parts)], part].concat();
        pipe.send(&frame, wait_ms)?;
    }
    Some(())
}

/// One [send] sent, its first frame waited for `wait_ms` and each other one for a second.
pub fn receive(pipe: &mut impl Pipe, wait_ms: u64) -> Option<Vec<u8>> {
    let (mut out, mut wait) = (Vec::new(), wait_ms);
    loop {
        let frame = pipe.receive(wait)?;
        let (more, part) = frame.split_first()?;
        out.extend(part);
        if *more == 0 {
            return Some(out);
        }
        if out.len() > MOST {
            return None;
        }
        wait = 1_000;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::collections::VecDeque;

    // what is sent comes back, a frame longer than any refused
    #[derive(Default)]
    struct Echo(VecDeque<Vec<u8>>, Vec<u64>);

    impl Pipe for Echo {
        fn send(&mut self, frame: &[u8], _: u64) -> Option<()> {
            let length = crate::message::frame_length(*frame.first_chunk()?)?;
            self.0.push_back(frame[4..].to_vec());
            (frame.len() == 4 + length).then_some(())
        }
        fn receive(&mut self, wait_ms: u64) -> Option<Vec<u8>> {
            self.1.push(wait_ms);
            self.0.pop_front()
        }
    }

    #[test]
    fn a_message_of_any_length_comes_whole() {
        for length in [0, 1, PART, PART + 1, 300_000] {
            let mut pipe = Echo::default();
            let sent: Vec<u8> = (0..length).map(|n| n as u8).collect();
            send(&mut pipe, &sent, 5).unwrap();
            assert_eq!(pipe.0.len(), length.div_ceil(PART).max(1), "{length}");
            assert!(receive(&mut pipe, 9).unwrap() == sent, "{length}");
            assert!(pipe.1[0] == 9 && pipe.1[1..].iter().all(|w| *w == 1_000));
        }
    }

    #[test]
    fn one_that_never_ends_or_has_no_beginning_is_none() {
        let more = [&[1][..], &[7; PART]].concat();
        let mut pipe = Echo(std::iter::repeat_n(more, MOST / PART + 2).collect(), Vec::new());
        assert_eq!(receive(&mut pipe, 0), None);
        assert!(!pipe.0.is_empty(), "given up at the limit");
        assert_eq!(receive(&mut Echo([vec![]].into(), Vec::new()), 0), None);
    }
}
