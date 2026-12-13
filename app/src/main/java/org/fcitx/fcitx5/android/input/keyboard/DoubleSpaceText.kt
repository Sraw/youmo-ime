/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum

/** 连按两下空格's choices, by the board crate's `double_space::text_of`. */
enum class DoubleSpaceText(override val stringRes: Int) : ManagedPreferenceEnum {
    Off(R.string.double_space_off),
    FullStop(R.string.double_space_full_stop),
    Comma(R.string.double_space_comma),
    Pause(R.string.double_space_pause),
    Exclamation(R.string.double_space_exclamation),
    Question(R.string.double_space_question),
}
