/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates.horizontal

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum

/** 候选栏最多显示几个词, stored by name; [count] 0 is as many as fit. */
enum class CandidateBarCount(val count: Int, override val stringRes: Int) : ManagedPreferenceEnum {
    Auto(0, R.string.candidate_bar_count_auto),
    Three(3, R.string.candidate_bar_count_3),
    Four(4, R.string.candidate_bar_count_4),
    Five(5, R.string.candidate_bar_count_5),
    Six(6, R.string.candidate_bar_count_6),
    Seven(7, R.string.candidate_bar_count_7),
    Eight(8, R.string.candidate_bar_count_8),
}
