//! 0.7.3's table firsts by the calls HarmonyOS's keyboard makes as it opens (Typing.ets, Settle.ets): N-API's own glue
//! is a call each to the typist's.

use std::path::Path;
use std::time::Duration;
use youmo_engine::learn::testing::{firsts_in, record_of_073};
use youmo_pack::testing::{scratch, stored_zip};
use youmo_typist::opener::Opener;
use youmo_typist::typist::WordKind;

#[test]
fn an_old_table_first_stays_till_the_stored_settings_are_told() {
    let dir = scratch("ohos-old-order");
    let (pack, user) = (dir.join("text.youmopack"), dir.join("engine"));
    let data = std::fs::read(Path::new(env!("CARGO_MANIFEST_DIR")).join("../parity/fixture.data")).unwrap();
    std::fs::write(&pack, stored_zip(&[("manifest.json", b"{}"), ("engine/pinyin.data", &data)])).unwrap();
    record_of_073(&user);
    let cloud = Some("云".to_string());
    for told in [false, true] {
        let mut t = Opener::new().open(&pack, Some(&user), 0, Duration::ZERO).unwrap().unwrap();
        t.set_use_habits(true).unwrap();
        t.user_words(WordKind::Learned).unwrap();
        if told {
            // the 调频 the keyboard's settings file still has (Settings.engineOptions)
            t.set_options("HIGH", &[("Wubi/OrderPolicy".to_string(), "Freq".to_string())]).unwrap();
        }
        assert!(t.close(5000).unwrap());
        let moved = if told { (None, cloud.clone(), true) } else { (cloud.clone(), None, false) };
        assert_eq!(firsts_in(&user), moved);
    }
}
