//! Whether the program that runs is still the one installed.

use std::io;
use std::path::PathBuf;
use std::time::Duration;
use youmo_os_file::FileId;

const LOOK: Duration = Duration::from_secs(3);

/// This process's program file, as it was at the start.
#[derive(Clone)]
pub struct Own {
    file: PathBuf,
    id: FileId,
}

impl Own {
    /// To be asked for at the start: later the file there may be another.
    pub fn new() -> io::Result<Own> {
        Own::of(std::env::current_exe()?)
    }

    /// The same of the program file `file`.
    pub fn of(file: PathBuf) -> io::Result<Own> {
        let id = FileId::at(&file)?;
        Ok(Own { file, id })
    }

    /// Another file is there, or none. The id is not another's while the program runs: it holds its file.
    pub fn replaced(&self) -> bool {
        FileId::at(&self.file).map_or_else(|e| e.kind() == io::ErrorKind::NotFound, |id| id != self.id)
    }

    /// Calls `then` once it is, or `else_too` says so, on a thread of its own.
    pub fn watch(self, else_too: impl Fn() -> bool + Send + 'static, then: impl FnOnce() + Send + 'static) {
        std::thread::spawn(move || {
            while !self.replaced() && !else_too() {
                std::thread::sleep(LOOK);
            }
            then();
        });
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_file_put_over_it_and_none_at_all_are_told_and_another_beside_it_is_not() {
        let dir = tempfile::tempdir().unwrap();
        let (file, other) = (dir.path().join("engine"), dir.path().join("new"));
        std::fs::write(&file, "1").unwrap();
        // as a running program has it
        let _held = std::fs::File::open(&file).unwrap();
        let own = || Own::of(file.clone()).unwrap();
        let first = own();
        std::fs::write(&other, "1").unwrap();
        assert!(!first.replaced());
        std::fs::rename(&other, &file).unwrap();
        assert!(first.replaced());
        let second = own();
        std::fs::remove_file(&file).unwrap();
        assert!(second.replaced());
    }
}
