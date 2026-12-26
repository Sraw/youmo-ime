//! 自定义短语 and 常用词, Android's files under the shared `host` directory: the app's pages write them, and the keyboard takes
//! a word out of them. Both under one lock, so neither loses the other's change.

use crate::files::Kept;
use std::io::{self, ErrorKind};
use std::path::PathBuf;
use youmo_typist::typist::{SaveList, UserList, list_merged};

const DIR: &str = "pinyin";

fn name(list: UserList) -> &'static str {
    match list {
        UserList::Phrases => "customphrase",
        UserList::CommonWords => "commonwords.txt",
    }
}

pub struct Lists(Kept);

impl Lists {
    pub fn new(host: &str) -> Self {
        Self(Kept::new(PathBuf::from(host).join(DIR)))
    }

    // None: no file yet, and what the caller read of an older version's is all there is
    fn read(kept: &Kept, list: UserList) -> io::Result<Option<String>> {
        let text = kept.read(name(list))?.map(String::from_utf8);
        text.transpose().map_err(|_| ErrorKind::InvalidData.into())
    }

    /// The page's [text], over the file only while that is [was], what the page read; else false, nothing written.
    pub fn put(&self, list: UserList, was: &str, text: &str) -> io::Result<bool> {
        self.0.locked(|kept| {
            if Self::read(kept, list)?.is_some_and(|t| t != was) {
                return Ok(false);
            }
            kept.replace(name(list), text.as_bytes()).map(|_| true)
        })
    }

    /// The keyboard's change, from [base] to [mine], made to the file as it is now.
    pub fn change(&self, list: UserList, base: &str, mine: &str) -> io::Result<()> {
        self.0.locked(|kept| {
            let text = list_merged(list, base, mine, Self::read(kept, list)?.as_deref().unwrap_or(base))
                .ok_or(ErrorKind::InvalidData)?;
            kept.replace(name(list), text.as_bytes())
        })
    }

    /// For [Typist::keep_lists](youmo_typist::typist::Typist::keep_lists).
    pub fn saver(self) -> SaveList {
        Box::new(move |list, base, mine| self.change(list, base, mine))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use std::path::Path;

    fn text(dir: &Path, list: UserList) -> String {
        fs::read_to_string(dir.join(DIR).join(name(list))).unwrap()
    }

    // @Uat("WD-43")
    #[test]
    fn what_the_keyboard_deletes_goes_from_the_file_as_the_page_left_it_since() {
        let dir = tempfile::tempdir().unwrap();
        let lists = Lists::new(dir.path().to_str().unwrap());
        let (phrases, common) = (UserList::Phrases, UserList::CommonWords);
        assert!(lists.put(phrases, "", "dz,1=北京\ndz,2=上海\nsj,1=手机\n").unwrap());
        assert!(lists.put(phrases, "dz,1=北京\ndz,2=上海\nsj,1=手机\n", "dz,1=北京\ndz,2=上海\nyx,1=邮箱\n").unwrap());
        lists.change(phrases, "dz,1=北京\ndz,2=上海\nsj,1=手机\n", "dz,2=上海\nsj,1=手机\n").unwrap();
        assert_eq!(text(dir.path(), phrases), "dz,2=上海\nyx,1=邮箱\n", "the page's added and removed both kept");
        let file = "# youmo-common-words 1\n尼尼[ni'ni]\t米\t糸\n# 我的\n";
        assert!(lists.put(common, "", file).unwrap());
        lists.change(common, file, "# youmo-common-words 1\n尼尼[ni'ni]\t米\n").unwrap();
        assert_eq!(text(dir.path(), common), "# youmo-common-words 1\n尼尼[ni'ni]\t米\n# 我的\n");
    }

    // @Uat("WD-43")
    #[test]
    fn a_page_does_not_write_over_what_the_keyboard_deleted_since() {
        let dir = tempfile::tempdir().unwrap();
        let lists = Lists::new(dir.path().to_str().unwrap());
        let list = UserList::Phrases;
        assert!(lists.put(list, "", "dz,1=北京\n").unwrap());
        lists.change(list, "dz,1=北京\n", "").unwrap();
        assert!(!lists.put(list, "dz,1=北京\n", "dz,1=北京\nyx,1=邮箱\n").unwrap());
        assert_eq!(text(dir.path(), list), "");
    }

    // @Uat("WD-43")
    #[test]
    fn with_no_file_yet_what_was_read_elsewhere_is_kept_whole() {
        let dir = tempfile::tempdir().unwrap();
        let lists = Lists::new(dir.path().to_str().unwrap());
        lists.change(UserList::Phrases, "dz,1=北京\nyx,1=邮箱\n", "yx,1=邮箱\n").unwrap();
        assert_eq!(text(dir.path(), UserList::Phrases), "yx,1=邮箱\n");
        assert!(lists.put(UserList::CommonWords, "older", "newer").unwrap());
        assert_eq!(text(dir.path(), UserList::CommonWords), "newer");
    }

    // @Uat("WD-84")
    #[test]
    fn a_file_that_does_not_read_or_is_a_later_versions_is_left_as_it_is() {
        let dir = tempfile::tempdir().unwrap();
        let at = dir.path().join(DIR);
        fs::create_dir_all(&at).unwrap();
        let lists = Lists::new(dir.path().to_str().unwrap());
        fs::write(at.join("customphrase"), [0xff, 0xfe]).unwrap();
        assert!(lists.change(UserList::Phrases, "dz,1=北京\n", "").is_err());
        assert!(lists.put(UserList::Phrases, "", "dz,1=北京\n").is_err());
        assert_eq!(fs::read(at.join("customphrase")).unwrap(), [0xff, 0xfe]);
        let later = "# youmo-common-words 2\n";
        fs::write(at.join("commonwords.txt"), later).unwrap();
        assert!(lists.change(UserList::CommonWords, "", "").is_err());
        assert_eq!(text(dir.path(), UserList::CommonWords), later);
    }
}
