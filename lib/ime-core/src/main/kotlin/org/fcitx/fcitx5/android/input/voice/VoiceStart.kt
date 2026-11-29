/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.input.bar.ToolbarButton
import org.fcitx.fcitx5.android.input.bar.ToolbarConfig

/** How a talk starts as the keyboard is set now: the 语音输入 page's 怎么开始说话 line. */
enum class VoiceStart {
    HOLD_OR_MIC,
    HOLD,
    MIC,
    NEITHER,
    ;

    companion object {
        fun of(holdTalks: Boolean, micOnBar: Boolean): VoiceStart = when {
            holdTalks && micOnBar -> HOLD_OR_MIC
            holdTalks -> HOLD
            micOnBar -> MIC
            else -> NEITHER
        }

        /** Ticked on the toolbar or the bar's right; one the bar has no slot for is in ⋯'s panel, still a tap away. */
        fun micOnBar(config: ToolbarConfig): Boolean =
            config.items.any { it is ToolbarConfig.Item.Button && it.button == ToolbarButton.Voice && it.shown }
    }
}
