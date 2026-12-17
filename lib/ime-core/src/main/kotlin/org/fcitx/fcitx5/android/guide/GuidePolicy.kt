/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

/** What opening the app shows: the full guide, the version intros, the system's two steps, or nothing. */
object GuidePolicy {

    /** How the app was opened. */
    enum class Entry {
        /** The launcher's icon, or anything carrying no route the keyboard sends. */
        LAUNCHER,

        /** The keyboard's 需要导入文字包. */
        PACK_GATE,

        /** Another settings page the keyboard opens (快速输入, 输入法列表, 按键 …). */
        KEYBOARD_ROUTE,
    }

    /** A page to show; [version] only where pages of several versions are shown together. */
    data class Shown(val id: String, val version: String? = null)

    sealed interface Decision {
        /** The full guide from page [startAt]. */
        data class Full(val startAt: String) : Decision

        /** The intro [pages], after the two system steps if [system]; `intro_seen` becomes [newest] once the first is on screen. */
        data class Intro(val pages: List<Shown>, val system: Boolean, val newest: String) : Decision

        /** The two system steps alone; [seen]: `intro_seen` to write now (intros left with no page for this user). */
        data class SystemOnly(val seen: String? = null) : Decision

        /** [bySkip]: something was due but skipped in this process, which the log says. */
        data class None(val seen: String? = null, val bySkip: Boolean = false) : Decision
    }

    const val WELCOME = "welcome"
    const val ENABLE = "enable"
    const val SELECT = "select"
    const val PACK = "pack"
    const val IMS = "ims"
    const val FEATURE = "f:"

    val SETUP = listOf(WELCOME, ENABLE, SELECT, PACK, IMS)

    const val CAP = 6
}
