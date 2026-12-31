//! A recording in the microphone's place, at its pace, and a quiet room after it.

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::{Duration, Instant};

use crate::mic::{Device, Lost, Sink};

const BLOCK: usize = 320;

pub struct Recording(pub PathBuf);

struct Playing(Arc<AtomicBool>);

impl Drop for Playing {
    fn drop(&mut self) {
        self.0.store(false, Ordering::Relaxed);
    }
}

impl Device for Recording {
    fn open(&self, to: Sink, _: Lost, _: &dyn Fn() -> bool) -> Result<Box<dyn Send>, String> {
        let bytes = std::fs::read(&self.0).map_err(|e| e.to_string())?;
        let sound = crate::voice::wav(&bytes)?;
        let on = Arc::new(AtomicBool::new(true));
        let plays = on.clone();
        std::thread::spawn(move || {
            let start = Instant::now();
            for n in 0u32.. {
                std::thread::sleep((start + Duration::from_millis(20) * n).saturating_duration_since(Instant::now()));
                if !plays.load(Ordering::Relaxed) {
                    return;
                }
                let from = (n as usize * BLOCK).min(sound.len());
                let mut block = sound[from..(from + BLOCK).min(sound.len())].to_vec();
                block.extend((block.len()..BLOCK).map(|i| (i * 7919 % 7) as i16 - 3));
                to(&block);
            }
        });
        Ok(Box::new(Playing(on)))
    }
}
