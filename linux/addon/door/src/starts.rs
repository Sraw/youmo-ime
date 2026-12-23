//! Starting the engine, and when to stop trying: one that ends at once would else be started again for ever.

use std::sync::Arc;
use std::sync::atomic::{AtomicU32, Ordering};

// tries in a row that started none
const TRIES: u32 = 3;

const NO_FOLDER: &str = "打不了中文：没有 XDG_RUNTIME_DIR，请从正常的桌面登录";
const NO_ENGINE: &str = "打不了中文：幽默输入法的引擎起不来，请注销再登录";

/// What came of the tries, told by the one thread that dials and read by the one that types.
#[derive(Clone, Default)]
pub struct Starts(Arc<AtomicU32>);

impl Starts {
    /// Starts one by `start`, which says whether it is there; no more after some that were not, until [Starts::met].
    pub fn try_one(&self, start: impl FnOnce() -> bool) {
        let failed = self.0.load(Ordering::Relaxed);
        if failed < TRIES {
            self.0.store(if start() { 0 } else { failed + 1 }, Ordering::Relaxed);
        }
    }

    /// An engine answered, whoever started it.
    pub fn met(&self) {
        self.0.store(0, Ordering::Relaxed);
    }

    /// There is no folder to have sockets in, and so no use in trying.
    pub fn nowhere(&self) {
        self.0.store(u32::MAX, Ordering::Relaxed);
    }

    /// What the user is to know of it.
    pub fn trouble(&self) -> Option<&'static str> {
        match self.0.load(Ordering::Relaxed) {
            u32::MAX => Some(NO_FOLDER),
            TRIES.. => Some(NO_ENGINE),
            _ => None,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_engine_that_never_stays_is_started_three_times_and_no_more_until_one_answers() {
        let (starts, mut tried) = (Starts::default(), 0);
        let mut go = |starts: &Starts, there: bool| {
            starts.try_one(|| {
                tried += 1;
                there
            });
            (tried, starts.trouble().is_some())
        };
        assert_eq!(go(&starts, false), (1, false));
        assert_eq!(go(&starts, true), (2, false));
        assert_eq!([(); 3].map(|()| go(&starts, false)), [(3, false), (4, false), (5, true)]);
        assert_eq!([(); 9].map(|()| go(&starts, true)), [(5, true); 9]);
        starts.met();
        assert_eq!(go(&starts, false), (6, false));
        starts.nowhere();
        assert_eq!((go(&starts, true), starts.trouble()), ((6, true), Some(NO_FOLDER)));
    }
}
