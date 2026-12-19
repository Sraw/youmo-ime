/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.shortcut.KeyCommand

/**
 * 两指手势's setting (`two_finger_gestures`) as the board crate's `two_finger` reads it, each way by its order: up,
 * down, left, right. A command this version does not know runs nothing and is kept as stored.
 */
object RustTwoFinger {
    const val WAYS = 4

    /** What each way runs now: a command's key, null for none and while off (or the library not loaded). */
    fun commands(stored: String): List<String?> =
        KeyPolicyDoor.ask(COMMANDS) { text(stored) }?.all { text() } ?: List(WAYS) { null }

    /** On or off, and each way as the settings page shows it: a command's key, `none`, or a later version's. */
    fun shown(stored: String): Pair<Boolean, List<String>>? =
        KeyPolicyDoor.ask(SHOWN) { text(stored) }?.let { r -> r.flag() to r.all { text()!! } }

    /** [stored] with [way] set to the command of [key] (`none`: none); [way] -1: turned on or off by [key] `on`/`off`. */
    fun with(stored: String, way: Int, key: String): String =
        KeyPolicyDoor.ask(WITH) { text(stored).number(way).text(key) }?.text() ?: stored

    /** The commands a way may run, under the key swipes' groups ([RustCommandGroups]'), in the picker's order after 无. */
    fun offered(): List<Pair<KeyCommand.Group, List<KeyCommand>>> = KeyPolicyDoor.ask(OFFERED) {}?.all {
        val group = text()!!.let { key -> KeyCommand.Group.entries.firstOrNull { it.key == key } }
        group to List(number()) { text()!! }.mapNotNull(KeyCommand::ofKey)
    }?.mapNotNull { (group, commands) -> group?.let { it to commands } }.orEmpty()

    private const val COMMANDS = 520
    private const val SHOWN = 521
    private const val WITH = 522
    private const val OFFERED = 523
}
