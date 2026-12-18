/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand

/**
 * The commands a key's way offers (or, [scroll], a scroll list's 加命令…) under their groups, in the order the pickers
 * show them: the board crate's `shortcut::grouped` (keys_door.rs's op 33), the one grouping of every platform. Where the
 * library did not load, [KeyCommand.group]'s alike.
 */
object RustCommandGroups {
    fun of(scroll: Boolean): List<Pair<KeyCommand.Group, List<KeyCommand>>> =
        KeyPolicyDoor.ask(33) { flag(scroll) }?.all {
            val group = text()!!.let { key -> KeyCommand.Group.entries.firstOrNull { it.key == key } }
            group to List(number()) { text()!! }.mapNotNull(KeyCommand::ofKey)
        }?.mapNotNull { (group, commands) -> group?.let { it to commands } } ?: (if (scroll) ScrollListStore.COMMANDS else KeyCommand.entries).let { all ->
            KeyCommand.Group.entries.map { g -> g to all.filter { it.group == g } }.filter { it.second.isNotEmpty() }
        }
}
