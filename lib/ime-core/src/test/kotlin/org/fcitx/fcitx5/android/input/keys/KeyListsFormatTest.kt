/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

import org.fcitx.fcitx5.android.scene.keys.DefaultList
import org.fcitx.fcitx5.android.scene.keys.Item
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

// contract: key_lists' stored @2 format, which a backup, a later version and a downgrade read back
class KeyListsFormatTest {
    private fun parse(vararg lines: String) = KeyLists.parse((listOf("@2") + lines).joinToString("\n"))!!

    @Test
    fun theThreeBodies() {
        val l = parse("full/q\tset\t*\t1\t!\tQ", "t9/1\tset\t:.\t…\t.", "fn/comma\toff", "full/w\tset\t!")
        assertEquals(UserList(false, listOf("1", "!", "Q"), First.Default), l[KeyId("full/q")])
        assertEquals(UserList(false, listOf("…", "."), First.Literal(".")), l[KeyId("t9/1")])
        assertEquals(UserList.Off, l[KeyId("fn/comma")])
        // a set of no items is off, as KeyLists.with stores it
        assertEquals(UserList.Off, l[KeyId("full/w")])
    }

    @Test
    fun noHeaderOrALaterOneIsNotThisFormat() {
        assertNull(KeyLists.parse(null))
        assertNull(KeyLists.parse(""))
        assertNull(KeyLists.parse("q 1 Q"))
        // @1's set held only the symbols above a row: upgraded, never read as @2's
        assertNull(KeyLists.parse("@1\nfull/q\toff"))
        assertNull(KeyLists.parse("@4\nfull/q\toff"))
        assertEquals(KeyLists.Empty, KeyLists.parse("@2"))
    }

    @Test
    fun aBadLineIsSkippedTheRestKept() {
        val l = parse("full/q", "full/w\tmaybe", "FULL/e\toff", "/x\toff", "full/\toff", "full/r\tset\t?\ta", "full/t\toff")
        assertEquals(setOf(KeyId("full/t")), l.lists.keys)
    }

    // Rust's KeyLists by the same table, board/tests/key_lists.rs
    @Test
    fun aFirstIsCutAsItsItemIs() {
        val key = KeyId("full/q")
        File("../engine-rs/board/tests/data/long_press_firsts.tsv").readLines().filterNot { it.startsWith("#") }.forEach { line ->
            val (stored, kept) = line.split('\t').map { it.replace('|', '\t') }
            assertEquals(stored, "@2\n$kept", KeyLists.Empty.plus(key, parse(stored)[key]!!).serialize())
        }
    }

    @Test
    fun itemsAreEscapedClippedAndCleaned() {
        val long = "一二三四五六七八九十一二三四五六七八"
        val l = parse("full/q\tset\t*\ta\\tb\t \t\t$long\ta\\tb\t\t.com")
        assertEquals(listOf("a\tb", long.take(16), ".com"), l[KeyId("full/q")]!!.items)
        val many = (1..60).joinToString("\t") { "s$it" }
        assertEquals(16, parse("full/q\tset\t*\t$many")[KeyId("full/q")]!!.items.size)
    }

    @Test
    fun aLaterLineWins() {
        assertEquals(UserList.Off, parse("full/q\tset\t*\t1", "full/q\toff")[KeyId("full/q")])
    }

    @Test
    fun writtenInOrderOfTheNamesAndReadBack() {
        val l = parse("t9/2\tset\t*\t@", "full/q\tset\t:Q\t1\tQ\tx\\\\y", "fn/comma\toff")
        val text = l.serialize()
        assertEquals("@2\nfn/comma\toff\nfull/q\tset\t:Q\t1\tQ\tx\\\\y\nt9/2\tset\t*\t@", text)
        assertEquals(l, KeyLists.parse(text))
        assertEquals("@2", KeyLists.Empty.serialize())
    }

    @Test
    fun aKeysOwnNameMayHoldASlash() {
        val l = parse("zyfull//\tset\t*\tㄥ")
        assertEquals("/", l.lists.keys.single().key)
        assertEquals(l, KeyLists.parse(l.serialize()))
    }

    // what an editor or a transfer adds around the header is not another format; only none of any version's migrates
    @Test
    fun theHeaderAroundBlanksAndAByteOrderMarkAndWhatMigrates() {
        assertEquals(UserList.Off, KeyLists.parse("\uFEFF @2 \r\nfull/q\toff")!![KeyId("full/q")])
        assertEquals(UserList.Off, KeyLists.parse("\n@2\nfull/q\toff")!![KeyId("full/q")])
        // a bare or garbled `@` header is no version's: migrated, never kept read only as a later one's
        for (old in listOf(null, "", "  ", "q ! 1", "t9/2 # @", "@", "@x\nfull/q\toff", "@1", "\uFEFF@1\n")) assertTrue("$old", KeyLists.needsMigration(old))
        for (kept in listOf("@2", "\uFEFF@2\n", "@3\nfull/q\toff", "@4\nfull/q\toff")) assertFalse(kept, KeyLists.needsMigration(kept))
    }

    // items marked, `@3`, each item `<marks>|<escaped>`

    private fun marked(vararg items: Pair<String, ItemMark?>, first: First = First.Default) =
        UserList(false, items.map { it.first }, first, items.mapNotNull { (t, m) -> m?.let { t to it } }.toMap())

    @Test
    fun itemsReadAtTheirFirstBar() {
        val l = KeyLists.parse("@3\nfull/q\tset\t*\t|a|b\t|\tv|\tv|v|x\t|a\\tb\t|x\\\\y\t|,\tnobar\tV|bad\t1|bad\tvz|kept\tzq|plain")!![KeyId("full/q")]!!
        // `|` alone, `v|` alone: no text, left out as any blank item
        assertEquals(listOf("a|b", "v|x", "a\tb", "x\\y", ",", "kept", "plain"), l.items)
        assertEquals(mapOf("v|x" to ItemMark.Variables, "kept" to ItemMark.Variables), l.marks)
    }

    @Test
    fun aMarkKeepsADefaultListAndTheLastOneGoneWritesTwo() {
        val default = DefaultList(emptyList(), listOf(Item(","), Item("。")), Item(","))
        val id = KeyId("fn/comma")
        val asIs = KeyLists.Empty.with(id, marked("," to ItemMark.AsIs, "。" to null), default)
        assertEquals(mapOf("," to ItemMark.AsIs), asIs[id]!!.marks)
        assertTrue(asIs.serialize().startsWith("@3\n"))
        // the same with no mark is the default's: nothing kept, `@2`
        val none = asIs.with(id, marked("," to null, "。" to null), default)
        assertNull(none[id])
        assertEquals("@2", none.serialize())
        // another key kept, marked no more: `@2`
        val other = KeyLists.Empty.with(KeyId("full/q"), marked("1" to null), null).with(id, marked("," to ItemMark.AsIs), null)
        assertTrue(other.serialize().startsWith("@3\n"))
        assertEquals("@2\nfull/q\tset\t*\t1", other.with(id, null, null).serialize())
    }
}
