/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

/**
 * The guide's and the version intros' stored state. [introSeen]: the newest intro shown, "" none, null not judged yet;
 * [introNever]: 以后不再显示; [guidePending]: the full guide not finished; [guideStep]: the page it was left on ("" none).
 */
data class GuideState(
    val introSeen: String?,
    val introNever: Boolean = false,
    val guidePending: Boolean = false,
    val guideStep: String = "",
) {
    companion object {
        /** A first start reading [firstRun] (null: never stored), whether the engine's directory and any resource pack are there. */
        fun hadData(firstRun: Boolean?, engineDir: Boolean, packs: Boolean): Boolean = firstRun == false || engineDir || packs

        /** Judged once: a fresh install takes the full guide and has seen up to [newestIntro]; an upgrade sees every intro. */
        fun classify(hadData: Boolean, newestIntro: String): GuideState =
            if (hadData) GuideState(introSeen = "") else GuideState(introSeen = newestIntro, guidePending = true)
    }
}
