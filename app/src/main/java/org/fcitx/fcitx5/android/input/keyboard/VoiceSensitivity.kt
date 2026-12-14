/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSensitivity

/** 语音输入 → 灵敏度, youmo-voice's `Sensitivity` by the same names. */
enum class VoiceSensitivity(override val stringRes: Int, val rs: RsSensitivity) : ManagedPreferenceEnum {
    Normal(R.string.voice_sensitivity_normal, RsSensitivity.NORMAL),
    High(R.string.voice_sensitivity_high, RsSensitivity.HIGH),
    Higher(R.string.voice_sensitivity_higher, RsSensitivity.HIGHER),
}
