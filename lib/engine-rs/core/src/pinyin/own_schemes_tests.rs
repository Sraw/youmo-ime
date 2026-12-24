use super::*;
use std::path::PathBuf;

struct Dir(PathBuf);

impl Dir {
    fn new(name: &str) -> Dir {
        let dir = std::env::temp_dir().join(format!("youmo-own-schemes-{}-{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        Dir(dir)
    }

    fn own(&self) -> OwnSchemes {
        OwnSchemes::at(&self.0)
    }
}

impl Drop for Dir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn xiaohe() -> String {
    SchemeKeys::built_in("XIAOHE").unwrap().write("我的小鹤", "").replace("编号=\n", "")
}

fn read(text: &str) -> SchemeRead {
    scheme_file::read(text.as_bytes()).unwrap()
}

// one key moved: ing off k
fn edited(text: &str) -> String {
    text.replace("ing=K", "ing=;")
}

fn names(own: &OwnSchemes) -> Vec<(String, String)> {
    own.list().into_iter().map(|s| (s.id, s.name)).collect()
}

fn pair(id: &str, name: &str) -> (String, String) {
    (id.into(), name.into())
}

// @Uat("SP-113")
#[test]
fn the_same_file_has_the_same_id_on_every_phone() {
    let (a, b) = (Dir::new("same-a"), Dir::new("same-b"));
    let id = a.own().keep(&read(&xiaohe()), "", Place::New).unwrap();
    assert_eq!(id, "own-dfc23538");
    let as_baidu_has_it = xiaohe().replace("[声母]\n", "[声母]\nb=b\np=P\n");
    assert_eq!(b.own().keep(&read(&as_baidu_has_it), "别的名字", Place::New).unwrap(), id);
    assert_eq!(names(&a.own()), [pair(&id, "我的小鹤")]);
}

// @Uat("SP-119")
#[test]
fn renamed_or_edited_it_keeps_its_id() {
    let d = Dir::new("edit");
    let own = d.own();
    let id = own.keep(&read(&xiaohe()), "", Place::New).unwrap();
    own.rename(&id, " 小\n鹤 改 ").unwrap();
    assert_eq!(names(&own), [pair(&id, "小鹤 改")]);
    let text = edited(&own.text(&id).unwrap());
    assert_eq!(own.keep(&read(&text), "", Place::Over(&id)).unwrap(), id);
    assert_eq!(names(&own), [pair(&id, "小鹤 改")]);
    assert!(own.text(&id).unwrap().contains("ing=;"));
    assert!(matches!(own.keep(&read(&text), "", Place::Over("own-00000000")), Err(KeepError::Gone)));
}

#[test]
fn a_scheme_edited_is_a_new_file_put_in_the_old_ones_place() {
    let d = Dir::new("whole");
    let own = d.own();
    let id = own.keep(&read(&xiaohe()), "", Place::New).unwrap();
    let before = own.text(&id).unwrap();
    let mut old = std::fs::File::open(own.file(&id).path()).unwrap();
    own.keep(&read(&edited(&before)), "", Place::Over(&id)).unwrap();
    let mut still = String::new();
    std::io::Read::read_to_string(&mut old, &mut still).unwrap();
    assert_eq!(still, before, "written over in place: cut short there, it is lost");
    assert_ne!(own.text(&id).unwrap(), before);
}

// @Uat("SP-120")
#[test]
fn deleted_and_imported_again_it_is_the_same_scheme_edited_or_not() {
    let d = Dir::new("again");
    let own = d.own();
    let id = own.keep(&read(&xiaohe()), "", Place::New).unwrap();
    let nameless = |t: &str| t.lines().filter(|l| !l.starts_with("编号")).map(|l| format!("{l}\n")).collect::<String>();
    own.keep(&read(&edited(&xiaohe())), "", Place::Over(&id)).unwrap();
    let after = nameless(&own.text(&id).unwrap());
    own.delete(&id).unwrap();
    assert_eq!((names(&own), own.name_of(&id)), (vec![], Some(("我的小鹤".into(), false))));
    assert_eq!(own.keep(&read(&after), "", Place::New).unwrap(), id, "as edited");
    own.delete(&id).unwrap();
    assert_eq!(own.keep(&read(&xiaohe()), "", Place::New).unwrap(), id, "as first imported");
    own.delete("../known").unwrap();
    assert!(own.name_of("own-12345678").is_none());
}

#[test]
fn one_already_here_is_said_and_kept_apart_only_as_a_copy() {
    let d = Dir::new("twin");
    let own = d.own();
    assert_eq!(own.twin(&read(&xiaohe())), None);
    let id = own.keep(&read(&xiaohe()), "", Place::New).unwrap();
    let twin = |same_keys| Some(Twin { id: id.clone(), name: "我的小鹤".into(), same_keys });
    assert_eq!(own.twin(&read(&xiaohe())), twin(true), "the same keys with no id");
    let shared = own.text(&id).unwrap();
    assert_eq!(own.twin(&read(&edited(&shared))), twin(false), "its id with other keys");
    let copy = own.keep(&read(&shared), "", Place::New).unwrap();
    assert_ne!(copy, id);
    assert_eq!(names(&own), [pair(&id, "我的小鹤"), pair(&copy, "我的小鹤 2")]);
}

#[test]
fn a_name_taken_gets_a_number_and_the_apps_own_names_are_taken() {
    let d = Dir::new("names");
    let own = d.own();
    let id = own.keep(&read(&xiaohe()), "小鹤", Place::New).unwrap();
    assert_eq!(names(&own), [pair(&id, "小鹤 2")]);
    own.rename(&id, &"长".repeat(30)).unwrap();
    let other = own.keep(&read(&edited(&xiaohe())), &"长".repeat(30), Place::New).unwrap();
    let kept = own.name_of(&other).unwrap().0;
    assert!(kept.ends_with("长 2") && kept.chars().count() == scheme_file::MOST_NAME, "{kept}");
}

// vn= apart from un= is written out syllable by syllable
#[test]
fn one_that_would_not_read_once_written_is_refused_and_nothing_kept() {
    let d = Dir::new("grows");
    let mut text = xiaohe().replace("un=Y\n", "un=Y\nvn=1\n").replace("vn=1\n", "vn=P\nvn=Q\nvn=S\nvn=D\n");
    let room = scheme_file::MOST_LINES - text.lines().count();
    let s = crate::pinyin::syllables();
    let rows = (0..s.count()).filter(|i| {
        let spelling = s.spelling(*i as i32);
        !["jun", "qun", "xun", "yun"].contains(&spelling) && spelling.contains(['a', 'e', 'i', 'o', 'u'])
    });
    let codes = rows.flat_map(|i| {
        let code = move |k: usize| (b'a' + ((i * 7 + k * 101) % 26) as u8) as char;
        (0..6).map(move |k| {
            format!("{}={}{}\n", s.spelling(i as i32), code(k), (b'a' + ((i / 26 + k * 5) % 26) as u8) as char)
        })
    });
    text.extend(codes.take(room));
    assert_eq!(text.lines().count(), scheme_file::MOST_LINES);
    let read = read(&text);
    let e = d.own().keep(&read, "", Place::New).unwrap_err();
    assert!(matches!(e, KeepError::Scheme(SchemeError::TooLarge)), "{e}");
    assert!(d.own().list().is_empty());
}

#[test]
fn a_scheme_listed_is_kept_whatever_becomes_of_its_row() {
    let d = Dir::new("row");
    std::fs::create_dir_all(d.0.join(DIR).join(KNOWN).join("x")).unwrap();
    let id = d.own().keep(&read(&xiaohe()), "", Place::New).unwrap();
    assert_eq!(names(&d.own()), [pair(&id, "我的小鹤")]);
}

#[test]
fn no_more_than_twenty() {
    let d = Dir::new("full");
    let own = d.own();
    let of = |i: usize| read(&xiaohe().replace("ing=K", &format!("ing={}", (b'A' + i as u8) as char)));
    for i in 0..MOST_SCHEMES {
        own.keep(&of(i), "", Place::New).unwrap();
    }
    assert_eq!(own.list().len(), MOST_SCHEMES);
    assert!(matches!(own.keep(&of(MOST_SCHEMES), "", Place::New), Err(KeepError::Full)));
    assert!(matches!(own.add_ready("ABC"), Err(KeepError::Full)));
    let first = own.list()[0].id.clone();
    own.keep(&of(MOST_SCHEMES), "", Place::Over(&first)).unwrap();
}

// @Uat("SP-115")
#[test]
fn a_ready_made_one_keeps_libimes_name_and_types_before_it_is_added() {
    let d = Dir::new("ready");
    let own = d.own();
    let code = |s: &ShuangpinScheme| s.encode(crate::pinyin::syllables().id("shuang"));
    assert_eq!(own.load("ABC").and_then(code).as_deref(), Some("vt"), "0.4's setting, no file");
    own.add_ready("ABC").unwrap();
    own.rename("ABC", "我的 ABC").unwrap();
    own.add_ready("ABC").unwrap();
    assert_eq!(names(&own), [pair("ABC", "我的 ABC")]);
    own.keep(&read(&own.text("ABC").unwrap().replace("uang=T", "uang=Y")), "", Place::Over("ABC")).unwrap();
    assert_eq!(own.load("ABC").and_then(code).as_deref(), Some("vy"));
    assert!(own.add_ready("Xiaohe").is_err() && own.load("Xiaohe").is_none());
}

#[test]
fn a_file_that_does_not_read_is_listed_to_delete_and_types_nothing() {
    let d = Dir::new("bad");
    let own = d.own();
    let id = own.keep(&read(&xiaohe()), "", Place::New).unwrap();
    let first = own.load(&id).unwrap();
    assert!(std::ptr::eq(first, own.load(&id).unwrap()), "the same keys, the same scheme");
    let at = d.0.join(DIR).join(file_name(&id));
    for bad in [&b"junk"[..], &[0xFF; 9], &vec![b'a'; scheme_file::MOST_BYTES + 1]] {
        std::fs::write(&at, bad).unwrap();
        assert!(own.load(&id).is_none() && own.text(&id).is_none());
        assert_eq!(names(&own), [pair(&id, "我的小鹤")]);
        assert!(own.list()[0].keys.is_none());
    }
    std::fs::write(d.0.join(DIR).join("own-zz.youmosp"), xiaohe()).unwrap();
    std::fs::write(d.0.join(DIR).join("notes.txt"), "x").unwrap();
    assert_eq!(own.list().len(), 1);
    own.delete(&id).unwrap();
    assert!(own.list().is_empty() && !at.exists());
}

#[test]
fn known_ids_read_past_broken_lines_and_merge() {
    let rows = |t: &str| Known::parse(t.as_bytes());
    let a = "0000000000000001\town-00000001\t甲\n";
    let known = rows(&format!("{a}zz\town-00000001\t乙\n0000000000000002\t../x\t丙\nhalf"));
    assert_eq!(known.text(), a);
    let theirs = rows("0000000000000001\town-00000001\t新名\n0000000000000003\tABC\t智能ABC\n");
    assert_eq!(known.merged(&theirs).text(), "0000000000000001\town-00000001\t新名\n0000000000000003\tABC\t智能ABC\n");
    let many: String = (0..MOST_KNOWN + 5).map(|i| format!("{i:016x}\town-{i:08x}\t甲\n")).collect();
    assert_eq!(rows(&many).0.len(), MOST_KNOWN);
    assert_eq!(rows(&many).0[0].hash, 5);
}

#[test]
fn many_at_once_leave_whole_files() {
    let d = Dir::new("threads");
    std::thread::scope(|s| {
        for i in 0..8u8 {
            let own = d.own();
            s.spawn(move || {
                let r = read(&xiaohe().replace("ing=K", &format!("ing={}", (b'A' + i) as char)));
                own.keep(&r, "同名", Place::New).unwrap();
            });
        }
    });
    let list = d.own().list();
    assert!(list.len() == 8 && list.iter().all(|s| s.keys.is_some()));
    let mut names: Vec<&str> = list.iter().map(|s| s.name.as_str()).collect();
    names.dedup();
    assert_eq!(names, ["同名", "同名 2", "同名 3", "同名 4", "同名 5", "同名 6", "同名 7", "同名 8"]);
}
