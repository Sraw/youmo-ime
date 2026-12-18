/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.device.CpuFacts
import org.fcitx.fcitx5.android.device.DeviceProfile
import org.fcitx.fcitx5.android.device.ProfileStore
import org.fcitx.fcitx5.android.engine.rs.RustDeviceProfiles
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.data.voice.VoiceWritingManager
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.fcitx.fcitx5.android.scene.keys.KeyId

/** What lib/engine-rs decides by, said again here: a test that waits or measures needs the figure itself. */
object Shipped {
    /** A notice's time up: a line said, one that stays though typing goes on, one with a button. */
    const val SAID_MS = 1000L
    const val STEADY_MS = 2000L
    const val UNDO_MS = 3000L

    /** When a commit is looked for in the field, and how much before the cursor is read. */
    const val COMMIT_WAIT_MS = 800L
    const val COMMIT_READ = 32

    /** What the keyboard leaves of the app. */
    const val MIN_APP_DP = 120

    /** The floating keyboard resized as narrow as it goes. */
    const val FLOATING_MIN_DP = 260

    /** The floating keyboard never resized. */
    fun floatingDp(screenDp: Int): Int = (screenDp * 0.7f).toInt().coerceIn(300, 420).coerceAtMost(screenDp)
}

/** Each list kept though it is its key's default. */
fun keyLists(lists: Map<KeyId, UserList>): KeyLists = lists.entries.fold(KeyLists.Empty) { all, (key, list) -> all.plus(key, list) }

/** What a talk starting now writes of [text]: with the rules the file has, as the talk is given them. */
fun talkWrites(units: Boolean, text: String): String = VoiceWriting.written(units, VoiceWritingManager.rules(), text)

fun profileOf(facts: CpuFacts): DeviceProfile {
    val none = object : ProfileStore {
        override fun read() = emptyMap<String, String>()
        override fun write(values: Map<String, String?>) = true
    }
    return RustDeviceProfiles(none, "", { facts }, null).get()
}
