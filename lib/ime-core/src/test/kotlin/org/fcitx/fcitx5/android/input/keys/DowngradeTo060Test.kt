/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

import org.fcitx.fcitx5.android.input.layout.RenamedKeys
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** What 0.6.0 makes of what this version writes: its readers rewritten here by its rules, not its code, which this version no longer has. */
class DowngradeTo060Test {

    // 0.6.0's KeyLists.parse is null for any header but `@2`; needsMigration only for none, no number or `@1`
    private object KeyLists060 {
        fun parses(text: String) = text.trimStart { it.isWhitespace() || it == '﻿' }.lineSequence().first().trimEnd() == "@2"
        fun needsMigration(text: String): Boolean {
            val h = text.trimStart { it.isWhitespace() || it == '﻿' }.lineSequence().first().trimEnd()
            return !Regex("@[0-9]+").matches(h) || h == "@1"
        }

        // KeyListsCache: none of this format's and none to migrate: Empty, the defaults, nothing written over
        fun usesDefaults(text: String) = !parses(text) && !needsMigration(text)
    }

    // 0.6.0's SwipeSlot.parseValue: a value it knows kept, any other line skipped, the slot its preset
    private object SwipeSlots060 {
        fun kept(text: String): Map<String, String> = text.split('\n').drop(1).mapNotNull { line ->
            val name = line.substringBefore('\t')
            val value = line.substringAfter('\t')
            val known = value == "first" || value == "none" || value.startsWith("text:") ||
                org.fcitx.fcitx5.android.input.shortcut.KeyCommand.ofKey(value) != null
            if (known) name to value else null
        }.toMap()
    }

    @Test
    fun listsOfNoMarkAreReadBy060AsBefore() {
        val text = KeyLists.of(mapOf(KeyId("full/q") to UserList(false, listOf("1", "Q")))).serialize()
        assertTrue(KeyLists060.parses(text))
    }

    @Test
    fun listsMarkedAre060sDefaultsNeverWrittenOver() {
        val text = KeyLists.of(mapOf(KeyId("full/q") to UserList(false, listOf("\$day", "Q"), marks = mapOf("\$day" to ItemMark.Variables)))).serialize()
        assertTrue(text.startsWith("@3"))
        assertFalse(KeyLists060.parses(text))
        assertTrue(KeyLists060.usesDefaults(text))
        // back on this version: read as written
        assertEquals(mapOf("\$day" to ItemMark.Variables), KeyLists.parse(text)!![KeyId("full/q")]!!.marks)
    }

    @Test
    fun aSlotOfVariablesIsSkippedBy060TheOthersKept() {
        val text = SwipeSlots.Default.with("full/q", false, SwipeSlot.Text("\$day", variables = true))
            .with("full/w", false, SwipeSlot.Text("w")).serialize()
        val kept = SwipeSlots060.kept(text)
        assertNull(kept["full/q.down"])
        assertEquals("text:w", kept["full/w.down"])
    }

    // contract: 0.6.0's readers (their rules as KeyLists060, SwipeSlots060) skip the `#copied` line, every other line as it was
    @Test
    fun theLuan17CopyAndItsMarkLeave060sFullKeysAsTheyWere() {
        val full = KeyLists.of(mapOf(KeyId("full/h") to UserList(false, listOf("h", "H")), KeyId("full/q") to UserList(false, listOf("1", "Q")))).serialize()
        val swipes = SwipeSlots.Default.with("full/h", false, SwipeSlot.Text("w")).serialize()
        val (lists, slots) = RenamedKeys.luan17(full, swipes)
        assertTrue(KeyLists060.parses(lists!!))
        // the mark's line names no key: 0.6.0 skips it, every full/ line as it was
        val kept = lists.lines().drop(1).filter { '/' in it.substringBefore('\t') }
        assertTrue(full.lines().drop(1).all { it in kept })
        assertEquals("text:w", SwipeSlots060.kept(slots!!)["full/h.down"])
    }

    // contract: 0.6.0's save drops the `#copied` line it skipped; the copy runs again for the keys still unset
    @Test
    fun aMarkLostTo060sSaveCopiesOnlyTheLuan17KeysStillUnset() {
        val (lists, _) = RenamedKeys.luan17(KeyLists.of(mapOf(KeyId("full/h") to UserList(false, listOf("h")))).serialize(), null)
        // saved by 0.6.0: the mark's line gone, a luan17 key set there meanwhile, then full/s
        val own = UserList(false, listOf("mine"))
        val saved = KeyLists.of(KeyLists.parse(lists)!!.lists + (KeyId("luan17/h") to own) + (KeyId("full/s") to UserList(false, listOf("s")))).serialize()
        assertFalse(SwipeSlots.COPIED in saved)
        val again = KeyLists.parse(RenamedKeys.luan17(saved, null).first)!!
        assertEquals(own, again[KeyId("luan17/h")])
        assertEquals(UserList(false, listOf("s")), again[KeyId("luan17/s")])
    }

    // contract: as 乱序17's, 笔画's copies (the 3×3, then the 0) leave 0.6.0's t9 keys and 0 as they were; its own stroke/ lines name no board 0.6.0 has
    @Test
    fun theStrokeCopyAndItsMarkLeave060sNineKeysAsTheyWere() {
        val nine = KeyLists.of(mapOf(KeyId("t9/2") to UserList.Off, KeyId("t9/5") to UserList(false, listOf("5", "J")))).serialize()
        val swipes = SwipeSlots.Default.with("t9/2", false, SwipeSlot.Text("w")).with("fn/zero", true, SwipeSlot.Text("z")).serialize()
        val (lists, slots) = RenamedKeys.stroke(nine, swipes).let { (l, s) -> RenamedKeys.strokeZero(l, s) }
        assertTrue(KeyLists060.parses(lists!!))
        val kept = lists.lines().drop(1).filter { '/' in it.substringBefore('\t') }
        assertTrue(nine.lines().drop(1).all { it in kept })
        assertEquals("text:w", SwipeSlots060.kept(slots!!)["t9/2.down"])
        assertEquals("text:z", SwipeSlots060.kept(slots)["fn/zero.up"])
        // saved by 0.6.0 without the mark: copied again only where 笔画's key is still unset
        val own = UserList(false, listOf("mine"))
        val saved = KeyLists.of(KeyLists.parse(lists)!!.lists + (KeyId("stroke/2") to own) + (KeyId("t9/3") to UserList.Off)).serialize()
        assertFalse(SwipeSlots.COPIED in saved)
        val again = KeyLists.parse(RenamedKeys.stroke(saved, null).first)!!
        assertEquals(own, again[KeyId("stroke/2")])
        assertEquals(UserList.Off, again[KeyId("stroke/3")])
    }
}
