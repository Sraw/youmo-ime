//! Why an engine ended, for whoever had it started: a word in a file beside the sockets, as the bus does not pass an exit
//! code on. One that never came to say it leaves none.

use std::fs::{self, OpenOptions};
use std::io::{self, Read, Write};
use std::os::unix::fs::OpenOptionsExt;
use std::path::Path;

const FILE: &str = "ended";

// `youmo_desk::system::Ended`'s names
const SAID: [(&str, &str); 7] = [
    ("NotOurs", "打不了中文：幽默输入法的数据文件夹是另一个用户的，请改回自己名下，再注销登录"),
    ("Folder", "打不了中文：幽默输入法的数据文件夹建不了或打不开，请查查磁盘和权限，再注销登录"),
    ("NoLock", "打不了中文：幽默输入法的数据文件夹里写不了锁文件，请查查磁盘和权限，再注销登录"),
    ("NoLocks", "打不了中文：幽默输入法的数据文件夹所在的磁盘不能加锁（多半是网络盘），请换到本机磁盘"),
    ("Taken", "打不了中文：幽默输入法的数据文件夹被另一个引擎占着，请注销再登录"),
    ("NoSockets", "打不了中文：幽默输入法用不了 XDG_RUNTIME_DIR 文件夹，请注销再登录"),
    ("Failed", "打不了中文：幽默输入法的引擎出错退出了，请注销再登录"),
];

/// `why`: one of [SAID]'s names. `run`: the sockets' folder, this user's alone.
pub fn tell(run: &Path, why: &str) -> io::Result<()> {
    forget(run);
    let mut file = OpenOptions::new().write(true).create_new(true).mode(0o600).open(run.join(FILE))?;
    file.write_all(why.as_bytes())
}

/// Before an engine is started, so that what is there after is its.
pub fn forget(run: &Path) {
    let _ = fs::remove_file(run.join(FILE));
}

/// Its name of those in [SAID].
pub fn why(run: &Path) -> Option<&'static str> {
    let mut why = String::new();
    fs::File::open(run.join(FILE)).ok()?.take(32).read_to_string(&mut why).ok()?;
    SAID.iter().find(|(name, _)| *name == why).map(|(name, _)| *name)
}

/// What the user is to be told of it.
pub fn told(run: &Path) -> Option<&'static str> {
    said(why(run)?)
}

pub fn said(why: &str) -> Option<&'static str> {
    SAID.iter().find(|(name, _)| *name == why).map(|(_, said)| *said)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_last_ones_word_is_told_until_it_is_forgotten() {
        let run = std::env::temp_dir().join(format!("youmo-ended-{}", std::process::id()));
        fs::create_dir_all(&run).unwrap();
        assert_eq!(told(&run), None);
        tell(&run, "Folder").unwrap();
        tell(&run, "NoLocks").unwrap();
        assert_eq!(why(&run), Some("NoLocks"));
        assert!(told(&run).unwrap().contains("网络盘"));
        tell(&run, "another").unwrap();
        assert_eq!(told(&run), None);
        tell(&run, "Failed").unwrap();
        forget(&run);
        assert_eq!(told(&run), None);
        fs::remove_dir_all(run).unwrap();
    }
}
