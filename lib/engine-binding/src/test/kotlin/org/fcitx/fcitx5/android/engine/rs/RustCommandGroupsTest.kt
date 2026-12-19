/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.keys.ScrollListStore
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand.Group
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** keys_door.rs's op 33 through [RustCommandGroups]: the board crate's groups, which ime-core's [KeyCommand.group] mirrors. */
class RustCommandGroupsTest {
    @Test
    fun aWaysCommandsComeUnderTheSixGroupsEachInTheTablesOrder() {
        assertTrue(TouchLibrary.loaded)
        val groups = RustCommandGroups.of(scroll = false)
        assertEquals(Group.entries.toList(), groups.map { it.first })
        for ((group, commands) in groups) {
            assertEquals(group.name, KeyCommand.entries.filter { it.group == group }, commands)
        }
        assertEquals(listOf(KeyCommand.SelectAll, KeyCommand.FieldStart), groups[1].second.take(2))
    }

    @Test
    fun aScrollListsAreItsOwnUnderTheirGroups() {
        assertTrue(TouchLibrary.loaded)
        val groups = RustCommandGroups.of(scroll = true)
        assertEquals(ScrollListStore.COMMANDS.toSet(), groups.flatMap { it.second }.toSet())
        assertTrue(groups.none { it.first == Group.Stroke })
        for ((group, commands) in groups) assertEquals(ScrollListStore.COMMANDS.filter { it.group == group }, commands)
    }
}
