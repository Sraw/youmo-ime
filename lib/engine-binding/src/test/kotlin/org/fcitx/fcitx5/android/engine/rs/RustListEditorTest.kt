/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.rs.RustListEditor.Toward
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.keys.ItemMark
import org.fcitx.fcitx5.android.input.keys.KeyEdit
import org.fcitx.fcitx5.android.input.keys.UserList
import org.fcitx.fcitx5.android.scene.keys.DefaultList
import org.fcitx.fcitx5.android.scene.keys.Item
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** popup_door.rs's list being edited; how an action keeps the popup is held by menu_editor's own tests. */
class RustListEditorTest {

    private fun column(vararg items: String, marks: Map<String, ItemMark> = emptyMap(), max: Int = 24) =
        RustListEditor.scroll(items.toList(), marks, max)

    private fun menu(items: List<String>, first: String?, marks: Map<String, ItemMark> = emptyMap()) =
        RustListEditor.menu(KeyId("t9/2"), KeyEdit(items, first, if (marks.isEmpty()) null else UserList(false, items, marks = marks)), null)

    // in the middle of a wide board: a row's other places go right and left by turns
    private val on = RustListEditor.On(Box(0, -400, 1080, 900), Box(500, 300, 600, 450), 100, 10)

    private fun RustListEditor.rows(): List<String> =
        place(on, 90)!!.rows.reversed().map { row -> row.joinToString(" ") { items.getOrElse(it) { "_" } } }

    @Test
    fun aTapSelectsAndNothingMoves() {
        val e = column("a", "b", "c")
        e.tap(1)
        assertEquals(1, e.selected)
        assertTrue(e.canMoveLeft && e.canMoveRight && e.canDelete)
        e.tap(1)
        assertEquals(-1, e.selected)
        assertFalse(e.canDelete)
        assertEquals(listOf("a", "b", "c"), e.items)
    }

    // as the keyboard has it: 1 under the finger, the symbols above
    @Test
    fun aLongPressIsEditedWhereItPopsUp() {
        val row = listOf("Q", "1", "q", "w").map(::Item)
        val symbols = listOf("!", "@", "#").map(::Item)
        val e = RustListEditor.menu(KeyId("t9/2"), KeyEdit((row + symbols).map { it.text }, "1", null), DefaultList(row, symbols, row[1]))
        assertEquals(4, e.sizing(on).columns)
        val before = e.rows()
        assertEquals(2, before.size)
        assertEquals(listOf("!", "#", "@"), before[0].split(' ').filter { it != "_" }.sorted())
        val grid = e.place(on, 90)!!
        assertEquals("1", e.items[grid.start])
        assertEquals(2, grid.spots[e.items.indexOf("q")].row)
        assertTrue(e.dropOn(e.items.indexOf("Q"), e.items.indexOf("w")))
        assertEquals(listOf(before[0], before[1].map { if (it == 'Q') 'w' else if (it == 'w') 'Q' else it }.joinToString("")), e.rows())
        // off its row
        assertFalse(e.dropOn(e.items.indexOf("Q"), e.items.indexOf("@")))
        val right = before[1].split(' ').last()
        val at = e.items.indexOf(if (right == "Q") "w" else if (right == "w") "Q" else right)
        assertFalse(Toward.Right in e.steps(at))
        assertTrue(Toward.Left in e.steps(at))
        assertFalse(e.step(at, Toward.Right))
        assertTrue(e.step(at, Toward.Left))
        assertEquals("1", e.first)
        e.tap(e.items.indexOf("@"))
        e.makeFirst()
        assertEquals("@", e.first)
        assertFalse(e.canMakeFirst)
    }

    @Test
    fun aDraggedItemGoesWhereItIsDropped() = assertRows(
        "another item dragged past the selected one: the selection stays on its item" to {
            val e = column("a", "b", "c", "d").apply { tap(1) }
            e.dropOn(3, 0)
            assertEquals(listOf("d", "a", "b", "c"), e.items)
            assertEquals(2, e.selected)
        },
        "the selected item dragged: the selection goes with it" to {
            val e = column("a", "b", "c", "d").apply { tap(1) }
            e.dropOn(1, 3)
            assertEquals(listOf("a", "c", "d", "b"), e.items)
            assertEquals(3, e.selected)
        },
        "a drop out of the list moves nothing" to {
            val e = column("a", "b", "c", "d").apply { tap(1) }
            e.dropOn(0, 7)
            e.dropOn(-1, 0)
            assertEquals(listOf("a", "b", "c", "d"), e.items)
            assertEquals(1, e.selected)
        },
    )

    @Test
    fun theFirstDeletedPassesToTheFirstItemLeft() {
        val e = menu(listOf("a", "b"), "b")
        assertEquals("the first is selected as it opens", e.items.indexOf("b"), e.selected)
        e.delete()
        assertEquals("a", e.first)
        assertEquals(0, e.selected)
        e.delete()
        assertNull(e.first)
        assertEquals(-1, e.selected)
        e.add("x y")
        assertEquals("a list of none takes its first", "x", e.first)
        assertNull("no first keeps none", menu(listOf("ㄅ", "ㄉ"), null).apply { add("@") }.first)
        assertNull("one not there", menu(listOf("1", "a"), "z").first)
    }

    // a key holds 16 items: what does not fit is left out and said so
    @Test
    @Uat("KB-82")
    fun addStopsAtSixteen() {
        val e = menu(listOf("Q", "1", "q", "w", "!", "@", "#"), "1")
        assertTrue(e.add((1..9).joinToString(" ") { "s$it" }))
        assertEquals(16, e.items.size)
        assertFalse(e.add("x"))
        e.tap(0)
        e.delete()
        assertFalse(e.add("y z"))
        assertTrue("y" in e.items && "z" !in e.items)
        assertEquals(16, e.items.size)
        assertTrue(column().add((1..24).joinToString(" ")))
        assertFalse("once each", menu(listOf("a", "é"), "a").apply { add("é a é") }.items.size != 2)
    }

    @Test
    fun marksTurnedOnAndOffGoWithTheirItemAndNeverTogether() {
        val keys = setOf(",", ".")
        val e = column("\$day", ",", ".")
        e.tap(0)
        assertFalse(e.canMark(ItemMark.AsIs, keys))
        assertTrue(e.canMark(ItemMark.Variables, keys))
        e.tap(1)
        e.toggle(ItemMark.AsIs)
        assertEquals(ItemMark.AsIs, e.selectedMark)
        // the other one greyed while it is on
        assertFalse(e.canMark(ItemMark.Variables, keys))
        e.moveRight()
        assertEquals(listOf("\$day", ".", ","), e.items)
        assertEquals(ItemMark.AsIs, e.selectedMark)
        e.toggle(ItemMark.AsIs)
        assertNull(e.selectedMark)
        e.toggle(ItemMark.Variables)
        assertEquals(mapOf("," to ItemMark.Variables), e.marks)
        e.delete()
        assertEquals(emptyMap<String, ItemMark>(), e.marks)
    }

    // the field one item, blanks round it gone, a line break a space, 64 at most
    @Test
    fun anItemOfVariablesAdded() {
        val e = menu(listOf("a"), "a")
        assertTrue(e.add("  \$year 年\n\$month月 ", ItemMark.Variables))
        assertEquals(mapOf("\$year 年 \$month月" to ItemMark.Variables), e.marks)
        assertEquals("\$year 年 \$month月", RustListEditor.template("  \$year 年\n\$month月 "))
        e.add("x".repeat(70), ItemMark.Variables)
        assertEquals(ItemMark.Variables, e.marks["x".repeat(64)])
        val before = e.items
        assertTrue("nothing to add is no list full", e.add("  ", ItemMark.Variables))
        assertEquals(before, e.items)
    }

    // turned off, an item of variables over 16 would be cut where stored and no longer be the first
    @Test
    fun aLongItemOfVariablesKeepsItsMark() {
        val long = "\$year 年 \$month 月 \$day 日"
        val e = menu(listOf("a", long, "\$day"), long, mapOf(long to ItemMark.Variables, "\$day" to ItemMark.Variables))
        assertEquals(setOf(long, "\$day"), e.marks.keys)
        e.tap(e.items.indexOf(long))
        assertFalse(e.canMark(ItemMark.Variables, emptySet()))
        e.tap(e.items.indexOf("\$day"))
        assertTrue(e.canMark(ItemMark.Variables, emptySet()))
    }

    // the marks of them that can have it, the others added as ever; one with a mark keeps it
    @Test
    fun itemsAddedAsIs() {
        val e = column(marks = emptyMap())
        e.add(", a . ，", ItemMark.AsIs, setOf(",", "."))
        assertEquals(listOf(",", "a", ".", "，"), e.items)
        assertEquals(mapOf("," to ItemMark.AsIs, "." to ItemMark.AsIs), e.marks)
        assertTrue(e.add(",", ItemMark.Variables))
        assertEquals(ItemMark.AsIs, e.marks[","])
    }

    // 360 dp at 2 px a dp: the 1 27% across, five keys of its default list
    @Test
    fun onlyTheNineKeysOneSharesTheRoomThatKeepsItInTheMiddle() {
        val narrow = RustListEditor.On(Box(0, -400, 720, 400), Box(120, 0, 268, 100), 80, 12)
        val items = listOf("1", "~", ";", "^", ":")
        fun editor(id: String) = RustListEditor.menu(KeyId(id), KeyEdit(items, "1", null), null)
        assertEquals(listOf(5, 385), editor("t9/1").sizing(narrow).run { listOf(columns, room) })
        assertEquals(listOf(5, 720), editor("t9/2").sizing(narrow).run { listOf(columns, room) })
        val one = editor("t9/1")
        assertEquals(listOf("1", "～", ";", "……", ":"), one.shown(mapOf("~" to "～", "^" to "……")))
        assertEquals(listOf(4, 2, 0, 1, 3), one.place(narrow, 77)!!.rows.single())
        val keys = RustPopupKeys(narrow.outer, narrow.trigger, 80, 12, 5, 0, -1, centred = true)
        assertEquals(listOf(5, 385, 2), listOf(keys.columns, keys.room, keys.place(77, 0).column))
    }
}
