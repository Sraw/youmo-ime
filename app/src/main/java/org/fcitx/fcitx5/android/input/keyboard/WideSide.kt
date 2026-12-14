/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard

enum class WideSide(override val stringRes: Int, val side: SplitKeyboard.WideSide) : ManagedPreferenceEnum {
    Pad(R.string.wide_side_pad, SplitKeyboard.WideSide.PAD),
    Columns(R.string.wide_side_columns, SplitKeyboard.WideSide.COLUMNS),
    None(R.string.wide_side_none, SplitKeyboard.WideSide.NONE),
}
