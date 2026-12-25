/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.hardware

/** A hardware keyboard's input method shortcuts; what they switch is [Port.post]ed, in order with the keys' own jobs. */
object HardwareKeys {
    /** Read each key. */
    interface Port {
        val shortcutsOn: Boolean

        /** Not one of raw keys (a game's or a terminal), where every key is the app's, Ctrl+Space too. */
        val inTextField: Boolean

        /** In use before the current one when last kept: from English after a restart, the Chinese one to go back to. */
        val previous: String get() = ""

        fun post(job: suspend Host.() -> Unit)
    }

    /** The host's thread's. */
    interface Host {
        val current: String
        suspend fun enabled(): List<String>
        suspend fun activate(to: String, from: String, shortcut: HardwareShortcuts.Action)
    }
}
