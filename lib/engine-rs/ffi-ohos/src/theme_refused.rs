//! A theme import's refusal in the user's words, HarmonyOS's own for an encrypted Sogou skin: its library does not
//! open those (a mainland store's rights risk), and the shared sentence would call the skin broken.
use youmo_scene::skin::Reason;
use youmo_themes as t;

pub const SOGOU_REFUSED: &str = "鸿蒙版不能导入加密的搜狗皮肤，没加密的照常能导入。";

pub fn refused(r: &t::Refused, name: &str) -> String {
    match r {
        t::Refused::Skin(e) if matches!(e.reason, Reason::SogouEncrypted) => SOGOU_REFUSED.into(),
        _ => t::said::refused(r, name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::collections::BTreeMap;
    use std::path::Path;
    use youmo_scene::skin::pixels::Pixels;

    // as the device's Codec (themes.rs): nothing unsealed
    struct Sealed;

    impl t::Codec for Sealed {
        fn image_size(&self, _: &Path) -> Option<(u32, u32)> {
            None
        }
        fn font_reads(&self, _: &Path) -> bool {
            false
        }
        fn image(&self, _: &[u8], _: u64) -> Option<Pixels> {
            None
        }
        fn unseal(&self, _: &[u8]) -> Option<Vec<u8>> {
            None
        }
    }

    #[test]
    fn an_encrypted_sogou_skin_is_refused_in_one_plain_sentence() {
        let dir = tempfile::tempdir().unwrap();
        let skin = dir.path().join("a.ssf");
        let mut b = b"Skin\x03\x00\x00\x00".to_vec();
        b.extend([7u8; 64]);
        std::fs::write(&skin, b).unwrap();
        let themes = dir.path().join("themes");
        std::fs::create_dir(&themes).unwrap();
        let l = t::Layouts { texts: BTreeMap::new(), made: BTreeMap::new() };
        let how = t::Import { layouts: Some(&l), built_in: false };
        let r = t::open_here(&skin, "a.ssf", &themes, how, &Sealed).err().expect("refused");
        assert_eq!(refused(&r, "a.ssf"), SOGOU_REFUSED);
    }
}
