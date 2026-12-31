//! Who may change a file or a folder, by its owner and its list of rights.

/// Everything that changes a file or a folder, its rights and its name, or lets files be put into it.
pub const CHANGES: u32 = 0x2 | 0x4 | 0x10 | 0x40 | 0x100 | 0x1_0000 | 0x4_0000 | 0x8_0000 | 0x1000_0000 | 0x4000_0000;

// SYSTEM, the administrators, Windows' own installer
const TRUSTED: [&str; 3] =
    ["S-1-5-18", "S-1-5-32-544", "S-1-5-80-956008885-3418522649-1831038044-1853292631-2271478464"];

// who makes a file in the folder, and nobody but administrators does
const CREATOR_OWNER: &str = "S-1-3-0";

/// A line of the list.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Entry {
    /// It takes away: what others give is looked at as if it did not.
    pub denies: bool,
    /// For what is put into the folder, not the folder itself.
    pub inherit_only: bool,
    pub mask: u32,
    pub sid: String,
}

/// Whether only administrators and the system may change it. `entries`: None where there is no list, which lets everyone.
/// The owner may always give himself the rights.
pub fn is_administrators(owner: &str, entries: Option<&[Entry]>) -> bool {
    let trusted = |sid: &str| TRUSTED.contains(&sid);
    trusted(owner)
        && entries.is_some_and(|all| {
            let owners = |e: &Entry| e.inherit_only && e.sid == CREATOR_OWNER;
            all.iter().all(|e| e.denies || owners(e) || e.mask & CHANGES == 0 || trusted(&e.sid))
        })
}

/// Whether nobody but them has any right to it, not to read it either: who may read a file may hold it open.
pub fn is_administrators_alone(owner: &str, entries: Option<&[Entry]>) -> bool {
    let trusted = |sid: &str| TRUSTED.contains(&sid);
    trusted(owner) && entries.is_some_and(|all| all.iter().all(|e| e.denies || trusted(&e.sid)))
}

#[cfg(test)]
mod tests {
    use super::*;

    const ADMINISTRATORS: &str = "S-1-5-32-544";
    const USERS: &str = "S-1-5-32-545";
    const SIGNED_IN: &str = "S-1-5-11";
    const FULL: u32 = 0x1f_01ff;
    const MODIFY: u32 = 0x13_01bf;
    const READ_AND_RUN: u32 = 0x12_00a9;

    fn gives(sid: &str, mask: u32) -> Entry {
        Entry { denies: false, inherit_only: false, mask, sid: sid.into() }
    }

    #[test]
    fn a_file_any_other_may_read_is_not_theirs_alone() {
        let ours = [gives("S-1-5-18", FULL), gives(ADMINISTRATORS, FULL)];
        let alone = |more: Entry| is_administrators_alone(ADMINISTRATORS, Some(&[ours.as_slice(), &[more]].concat()));
        assert!(is_administrators_alone(ADMINISTRATORS, Some(&ours)));
        assert!(!alone(gives(USERS, READ_AND_RUN)) && !alone(gives("S-1-5-21-1-2-3-1001", 0x1)));
        assert!(alone(Entry { denies: true, ..gives(USERS, FULL) }));
        assert!(!is_administrators_alone(ADMINISTRATORS, None), "no list at all");
        assert!(!is_administrators_alone("S-1-5-21-1-2-3-1001", Some(&ours)), "its owner may change the list");
    }

    #[test]
    fn only_what_administrators_alone_may_change_is_theirs() {
        let ours = [gives("S-1-5-18", FULL), gives(ADMINISTRATORS, FULL), gives(USERS, READ_AND_RUN)];
        assert!(is_administrators(ADMINISTRATORS, Some(&ours)));
        assert!(is_administrators(ADMINISTRATORS, Some(&[])), "nobody has any");
        assert!(!is_administrators(ADMINISTRATORS, None), "no list at all");
        assert!(!is_administrators("S-1-5-21-1-2-3-1001", Some(&ours)), "its owner may change the list");
        assert!(!is_administrators("", Some(&ours)));
        let with = |more: Entry| [ours.as_slice(), &[more]].concat();
        assert!(
            !is_administrators(ADMINISTRATORS, Some(&with(gives(SIGNED_IN, MODIFY)))),
            "as on a drive of the user's"
        );
        for one in (0..32).map(|bit| 1_u32 << bit).filter(|one| CHANGES & one != 0) {
            assert!(!is_administrators(ADMINISTRATORS, Some(&with(gives(USERS, one)))), "{one:#x}");
        }
        assert_eq!(READ_AND_RUN & CHANGES, 0);
        assert_eq!(FULL & CHANGES, CHANGES & !0x5000_0000, "all but the generic ones");
        // what CREATOR OWNER has under Program Files, and a denial, which gives nothing
        let creator = Entry { inherit_only: true, ..gives("S-1-3-0", 0x1000_0000) };
        assert!(is_administrators(ADMINISTRATORS, Some(&with(creator.clone()))));
        assert!(!is_administrators(ADMINISTRATORS, Some(&with(Entry { inherit_only: false, ..creator }))));
        let below = Entry { inherit_only: true, ..gives(USERS, MODIFY) };
        assert!(!is_administrators(ADMINISTRATORS, Some(&with(below))), "they may change what is in it");
        assert!(is_administrators(ADMINISTRATORS, Some(&with(Entry { denies: true, ..gives(USERS, MODIFY) }))));
    }
}
