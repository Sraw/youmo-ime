//! How far an import is, and its 取消: told by the thread that imports, shown and cancelled by the page.

use std::sync::{Mutex, MutexGuard, PoisonError};

/// Android's `dict_progress_` lines.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Step {
    /// The file is on its way here.
    #[default]
    Reading,
    Analysing,
    Converting,
    Saving,
    Compiling,
    Merging,
    Writing,
    /// The user dictionary's import, which tells no share; and any that waits its turn.
    Importing,
}

#[derive(Clone, Copy, Debug, Default)]
struct At {
    step: Step,
    percent: Option<u32>,
    cancelled: bool,
    settled: bool,
    #[cfg(test)]
    cancel_at: Option<Step>,
}

#[derive(Debug, Default)]
pub struct ImportWork {
    at: Mutex<At>,
}

impl ImportWork {
    /// Of a file read already, till the import comes to its turn.
    pub fn importing() -> ImportWork {
        ImportWork { at: Mutex::new(At { step: Step::Importing, ..At::default() }) }
    }

    #[cfg(test)]
    pub(crate) fn cancelled_at(step: Step) -> ImportWork {
        ImportWork { at: Mutex::new(At { cancel_at: Some(step), ..At::default() }) }
    }

    fn at(&self) -> MutexGuard<'_, At> {
        self.at.lock().unwrap_or_else(PoisonError::into_inner)
    }

    /// [share] of [step] is done; false once cancelled.
    pub fn went(&self, step: Step, share: f32) -> bool {
        self.now(step, Some((share.clamp(0.0, 1.0) * 100.0) as u32))
    }

    /// [step], which tells no share, is begun; false once cancelled.
    pub fn began(&self, step: Step) -> bool {
        self.now(step, None)
    }

    fn now(&self, step: Step, percent: Option<u32>) -> bool {
        let mut at = self.at();
        (at.step, at.percent) = (step, percent);
        #[cfg(test)]
        if at.cancel_at == Some(step) {
            at.cancelled = true;
        }
        !at.cancelled
    }

    /// 取消: false where the import can no longer be left undone.
    pub fn cancel(&self) -> bool {
        let mut at = self.at();
        at.cancelled |= !at.settled;
        at.cancelled
    }

    /// No 取消 from here on; false where one came first.
    pub fn settle(&self) -> bool {
        let mut at = self.at();
        at.settled = !at.cancelled;
        at.settled
    }

    pub fn cancelled(&self) -> bool {
        self.at().cancelled
    }

    pub fn cancellable(&self) -> bool {
        let at = self.at();
        !at.cancelled && !at.settled
    }

    pub fn step(&self) -> Step {
        self.at().step
    }

    /// Of the step under way; none where it tells no share.
    pub fn percent(&self) -> Option<u32> {
        self.at().percent
    }

    pub fn said(&self) -> String {
        let At { step, percent, cancelled, .. } = *self.at();
        if cancelled {
            return "正在取消…".into();
        }
        let step = match step {
            Step::Reading => "正在读取词库",
            Step::Analysing => "正在分析格式",
            Step::Converting => "正在转换",
            Step::Saving => "正在保存词库",
            Step::Compiling => "正在整理词条",
            Step::Merging => "正在和其他词库合并",
            Step::Writing => "正在写入",
            Step::Importing => "正在导入",
        };
        percent.map_or(format!("{step}…"), |p| format!("{step}… {p}%"))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_import_says_its_step_and_share_till_it_is_cancelled() {
        let work = ImportWork::default();
        assert_eq!((work.said().as_str(), work.percent()), ("正在读取词库…", None));
        assert_eq!(ImportWork::importing().said(), "正在导入…");
        assert!(work.went(Step::Merging, 0.427));
        assert_eq!((work.said().as_str(), work.percent()), ("正在和其他词库合并… 42%", Some(42)));
        assert!(work.cancel() && !work.cancellable());
        assert!(!work.went(Step::Writing, 0.5) && !work.began(Step::Importing) && !work.settle());
        assert_eq!(work.said(), "正在取消…");
    }

    #[test]
    fn one_settled_is_cancelled_no_more() {
        let work = ImportWork::default();
        assert!(work.cancellable() && work.settle());
        assert!(!work.cancellable() && !work.cancel() && !work.cancelled());
        assert!(work.went(Step::Importing, 1.0));
    }
}
