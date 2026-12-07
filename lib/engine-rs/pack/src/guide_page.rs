//! The guide's 导入文字包 page (ime-core's `GuidePackPage`): each thing said once, its status line first.

use crate::manifest::PackKind;
use crate::shelf::{ImportResult, Status};

/// The skip note (「不导入的话键盘不能打字」) while the keyboard has no text pack it can type with.
pub fn warns(status: &Status) -> bool {
    !matches!(status, Status::Ready(_))
}

/// Whether `result` only says what the status line (`status`, the text pack's) already does: the text pack in use
/// imported, replacing none or an older one of its engine. An older one over a newer is still said.
pub fn restates(result: &ImportResult, status: &Status) -> bool {
    let (ImportResult::Imported { manifest, replaced }, Status::Ready(now)) = (result, status) else {
        return false;
    };
    manifest.kind == PackKind::Text
        && now.same_as(manifest)
        && replaced.as_ref().is_none_or(|r| r.engine == manifest.engine && r.version <= manifest.version)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::manifest::Manifest;
    use crate::shelf::Refusal;

    fn m(kind: PackKind, engine: &str, version: i32) -> Manifest {
        Manifest { kind, version, format: 1, files: Vec::new(), key: "k".into(), engine: engine.into() }
    }

    fn imported(manifest: Manifest, replaced: Option<Manifest>) -> ImportResult {
        ImportResult::Imported { manifest, replaced }
    }

    #[test]
    fn warns_until_ready() {
        assert!(warns(&Status::Missing));
        assert!(warns(&Status::Damaged(m(PackKind::Text, "a", 1))));
        assert!(!warns(&Status::Ready(m(PackKind::Text, "a", 1))));
    }

    #[test]
    fn restates_only_the_text_pack_in_use_over_none_or_an_older_of_its_engine() {
        let now = m(PackKind::Text, "a", 2);
        let ready = Status::Ready(now.clone());
        assert!(restates(&imported(now.clone(), None), &ready));
        assert!(restates(&imported(now.clone(), Some(m(PackKind::Text, "a", 1))), &ready));
        assert!(restates(&imported(now.clone(), Some(m(PackKind::Text, "a", 2))), &ready));
        assert!(!restates(&imported(now.clone(), Some(m(PackKind::Text, "a", 3))), &ready));
        assert!(!restates(&imported(now.clone(), Some(m(PackKind::Text, "b", 1))), &ready));
        assert!(!restates(&imported(m(PackKind::Text, "a", 1), None), &ready));
        assert!(!restates(&imported(now.clone(), None), &Status::Damaged(now.clone())));
        let voice = m(PackKind::Voice, "a", 2);
        assert!(!restates(&imported(voice.clone(), None), &Status::Ready(voice)));
        assert!(!restates(&ImportResult::AlreadyThere(now.clone()), &ready));
        assert!(!restates(&ImportResult::Refused(Refusal::Unreadable("x".into())), &ready));
    }
}
