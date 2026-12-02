// SPDX-License-Identifier: LGPL-2.1-or-later
// SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors

/// A 模糊音 pair (`engine/pinyin/Fuzzy.kt`): either spelling also matches the other's syllables. Applies to a
/// whole initial or final, not chained: with `LN` and `LR`, `n` does not reach `r`.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Debug)]
pub enum Fuzzy {
    ZZh,
    CCh,
    SSh,
    LN,
    LR,
    FH,
    AnAng,
    EnEng,
    InIng,
    IanIang,
    UanUang,
    UOu,
    /// lü and lu, nü and nu
    VU,
}

impl Fuzzy {
    pub const ALL: [Fuzzy; 13] = [
        Fuzzy::ZZh,
        Fuzzy::CCh,
        Fuzzy::SSh,
        Fuzzy::LN,
        Fuzzy::LR,
        Fuzzy::FH,
        Fuzzy::AnAng,
        Fuzzy::EnEng,
        Fuzzy::InIng,
        Fuzzy::IanIang,
        Fuzzy::UanUang,
        Fuzzy::UOu,
        Fuzzy::VU,
    ];

    fn pair(self) -> (&'static str, &'static str) {
        match self {
            Fuzzy::ZZh => ("z", "zh"),
            Fuzzy::CCh => ("c", "ch"),
            Fuzzy::SSh => ("s", "sh"),
            Fuzzy::LN => ("l", "n"),
            Fuzzy::LR => ("l", "r"),
            Fuzzy::FH => ("f", "h"),
            Fuzzy::AnAng => ("an", "ang"),
            Fuzzy::EnEng => ("en", "eng"),
            Fuzzy::InIng => ("in", "ing"),
            Fuzzy::IanIang => ("ian", "iang"),
            Fuzzy::UanUang => ("uan", "uang"),
            Fuzzy::UOu => ("u", "ou"),
            Fuzzy::VU => ("v", "u"),
        }
    }

    /// The Kotlin enum's name: `Z_ZH`.
    pub fn name(self) -> &'static str {
        const NAMES: [&str; 13] = [
            "Z_ZH", "C_CH", "S_SH", "L_N", "L_R", "F_H", "AN_ANG", "EN_ENG", "IN_ING", "IAN_IANG", "UAN_UANG", "U_OU",
            "V_U",
        ];
        NAMES[self as usize]
    }

    pub fn of_name(name: &str) -> Option<Fuzzy> {
        Fuzzy::ALL.into_iter().find(|f| f.name() == name)
    }

    pub fn on_initial(self) -> bool {
        (self as usize) <= Fuzzy::FH as usize
    }

    pub fn applies_after(self, initial: &str) -> bool {
        match self {
            // the u of ju, qu, xu, yu is ü: jou is not a slip for it
            Fuzzy::UOu => !super::spelling_index::U_IS_V.contains(&initial),
            // only l and n have both lü and lu
            Fuzzy::VU => initial == "l" || initial == "n",
            _ => true,
        }
    }

    pub fn partner(self, part: &str) -> Option<&'static str> {
        let (a, b) = self.pair();
        if part == a {
            Some(b)
        } else if part == b {
            Some(a)
        } else {
            None
        }
    }
}
