/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.board

import org.fcitx.fcitx5.android.input.board.BoardDump.Action
import org.fcitx.fcitx5.android.input.board.BoardDump.Box
import org.fcitx.fcitx5.android.input.board.BoardDump.Display
import org.fcitx.fcitx5.android.input.board.BoardDump.Field
import org.fcitx.fcitx5.android.input.board.BoardDump.KeySpot
import org.fcitx.fcitx5.android.input.board.BoardDump.Kind
import org.fcitx.fcitx5.android.input.board.BoardDump.Pointer
import org.fcitx.fcitx5.android.input.board.BoardDump.Pref
import org.fcitx.fcitx5.android.input.board.BoardDump.Said
import org.fcitx.fcitx5.android.input.board.BoardDump.Touch
import org.fcitx.fcitx5.android.input.board.BoardDump.View
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test

class BoardDumpTest {

    private val dump = BoardDump(
        Display(393, 851, 440, landscape = false),
        listOf(
            Pref(0, "keyboard_glide", true),
            Pref(0, "count", 3),
            Pref(0, "big", 1L shl 40),
            Pref(0, "height", 0.5f),
            Pref(0, "lists", "@1\nnine\tt|，\t\"q\" \\ \u0001"),
            Pref(0, "set", setOf("b", "a b")),
        ),
        listOf(
            Field(3, 0x21, 0x6, "org.example", "前文 \"", "", 2, 2, "pinyin", restarting = false, enabled = listOf("pinyin", "keyboard-us")),
            View(5, 1080, 2208, Box(0, 1300, 1080, 2208)),
            Touch(120, Action.DOWN, 0, listOf(Pointer(0, 540.25f, 1800f, KeySpot("q", 0, 0.5f, 0.123f)))),
            Touch(160, Action.POINTER_DOWN, 1, listOf(Pointer(0, 541f, 1801f), Pointer(1, 10f, 2000.04f, KeySpot("k\"ey", 1, 0f, 1f)))),
            Touch(165, Action.MOVE, 0, listOf(Pointer(0, 5f, 6f), Pointer(1, 7f, 8f)), listOf(BoardDump.Sample(161, listOf(1f, 2f, 3f, 4f)), BoardDump.Sample(163, listOf(2f, 3f, 4f, 5f)))),
            Pref(170, "keyboard_glide", null),
            Said(180, Kind.ACT, "HostKeyAction(act=q)"),
            Said(181, Kind.EDIT, "commit \"a\\b\nc\rd\" 1"),
            Said(200, Kind.END, "text=\"你好\" sel=2,2"),
        ),
        packs = listOf("text"),
    )

    @Test
    fun whatIsWrittenReadsBackTheSame() {
        val text = BoardDump.write(dump)
        val back = BoardDump.parse(text)
        assertEquals(dump.display, back.display)
        assertEquals(dump.prefs, back.prefs)
        assertEquals(listOf("text"), back.packs)
        // a point is written to a tenth of a pixel, a spot to a thousandth
        val touch = back.lines[2] as Touch
        assertEquals(540.3f, touch.pointers[0].x, 0f)
        assertEquals(0.123f, touch.pointers[0].key!!.fy, 0f)
        assertEquals(dump.lines.filter { it !is Touch }, back.lines.filter { it !is Touch })
        assertEquals(dump.lines[4], back.lines[4])
        assertEquals(text, BoardDump.write(back))
    }

    @Test
    fun aLineIsOneRowEvenWithBreaksInIt() {
        val text = BoardDump.write(dump)
        assertEquals(1 + 1 + 1 + dump.prefs.size + dump.lines.size, text.trimEnd('\n').lines().size)
        assertTrue(text, "120 touch down 0 0:540.3,1800.0@\"q\"#0:0.500,0.123" in text)
    }

    @Test
    fun commentsAndBlankLinesAreSkipped() {
        val back = BoardDump.parse("# a note\n${BoardDump.HEAD}\n\n# another\n7 act X\n")
        assertEquals(listOf(Said(7, Kind.ACT, "X")), back.lines)
        assertEquals(null, back.display)
    }

    @Test
    fun anotherVersionOrABrokenLineIsRefusedSayingWhere() {
        listOf("board 2.0", "board 1", "board 1.x").forEach { head -> assertThrows(head, IllegalArgumentException::class.java) { BoardDump.parse("$head\n") } }
        val e = assertThrows(IllegalArgumentException::class.java) { BoardDump.parse("${BoardDump.HEAD}\n5 touch fly 0\n") }
        assertTrue(e.message, e.message!!.startsWith("line 2"))
        listOf("x act", "5 nothing", "5 pref q \"k\" 1", "5 pref s \"k\" \"open", "5 touch down 0 0:1,2@\"k\"0:1,1", "5 touch move 0 0:1,2 |4 1", "5 touch move 0 0:1,2 4 1,1", "5 pref s \"k\" \"\\u00\"")
            .forEach { row -> assertThrows(row, IllegalArgumentException::class.java) { BoardDump.parse("${BoardDump.HEAD}\n$row\n") } }
    }

    @Test
    fun aLaterMinorsNewKindOfLineIsSkippedOnlyThere() {
        val later = BoardDump.parse("board 1.${BoardDump.MINOR + 1}\n5 tick 3\n7 act X\n")
        assertEquals(listOf(Said(7, Kind.ACT, "X")), later.lines)
        assertThrows(IllegalArgumentException::class.java) { BoardDump.parse("${BoardDump.HEAD}\n5 tick 3\n") }
    }

    @Test
    fun anActionIsWrittenByFixedRules() {
        val near = listOf(BoardDump.Group("char" to 'b', "nx" to -1.0000004f, "stacked" to false))
        assertEquals(
            "HostKeyAction act=\"n\" code=49 touch={dx=0.000 dy=-0.003 w=39.273 near=[{char=\"b\" nx=-1.000 stacked=0}]} on=1 line=Up",
            BoardDump.act(
                "HostKeyAction", "act" to "n", "code" to 49, "skipped" to null,
                "touch" to BoardDump.Group("dx" to -0.0f, "dy" to -0.0028571102f, "w" to 39.272736f, "near" to near),
                "on" to true, "line" to Line.Up,
            ),
        )
        // thousandths, a half (exact in binary) rounded up, not to even; a `-` only below zero
        assertEquals("X a=0.063 b=-0.062 c=0.000 d=12.346 e=[]", BoardDump.act("X", "a" to 0.0625, "b" to -0.0625, "c" to -0.0004, "d" to 12.3456f, "e" to emptyList<Int>()))
    }

    @Test
    fun eachEscapedCharacterIsWrittenOneWayInTheActAndOnTheLine() {
        val act = BoardDump.act("CommitAction", "text" to "\"\\\n\t\r\u0001\u007f\u0085\u2028好")
        assertEquals("""CommitAction text="\"\\\n\t\u000d\u0001\u007f""" + "\u0085\u2028好\"", act)
        val line = BoardDump.line(Said(5, Kind.ACT, act))
        assertEquals("""5 act CommitAction text="\\"\\\\\\n\\t\\u000d\\u0001\\u007f""" + "\u0085\u2028好\"", line)
        assertEquals(act, (BoardDump.parse("${BoardDump.HEAD}\n$line\n").lines.single() as Said).text)
        assertThrows(IllegalArgumentException::class.java) { BoardDump.act("X", "v" to Float.NaN) }
    }

    private enum class Line { Up }
}
