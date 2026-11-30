/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.Fixtures.ink
import org.fcitx.fcitx5.android.scene.engine.Content
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.rules.KeyMarkYield
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.scene.skin.assertRows
import org.fcitx.fcitx5.android.scene.theme.Theme
import kotlin.math.floor
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// ⌫'s two marks on the floating boards: which are drawn where they are set (ContentTest is long enough)
class BackspaceMarksTest {
    private fun icons(s: Scene, id: String) = s.keys.first { it.id == id }.ops(false).filterIsInstance<Op.Icon>()

    private fun face(s: Scene, id: String) = (s.keys.first { it.id == id }.shape as Shape.Rect).box

    // where ⌫'s two marks are set ([at] null: the defaults) and which each board draws; [sides]: 清除 on the right half, 恢复 on the left
    private class Placement(val why: String, val at: Pair<KeyMarks.At, KeyMarks.At>?, val boards: List<String>, val sides: Boolean = false, val marks: (String) -> Set<String>)

    private val both = setOf("delete-sweep", "restore")

    private val floatingBoards = listOf("qwerty", "k14", "k18", "nine", "number", "symbols", "zhuyin", "zhuyin-nine")

    private val placements = listOf(
        // kept off ⌫'s paths, not its square, so the narrow ⌫s of floating 大千 and 注音九键 draw both too
        Placement("上滑 右上, 下滑 左上 (the defaults): side by side on top beside its icon", null, floatingBoards + "stroke", sides = true) { both },
        Placement("下滑 at 右下: the down one below, both drawn", KeyMarks.At.TopRight to KeyMarks.At.BottomRight, floatingBoards) { both },
        // 恢复 under ⌫'s paths meets them on the narrow ⌫s of floating 大千 and 注音九键 only
        Placement("下滑 at 左下: 恢复 left out only on 注音", KeyMarks.At.TopRight to KeyMarks.At.BottomLeft, floatingBoards) {
            if (it.startsWith("zhuyin")) setOf("delete-sweep") else both
        },
    )

    @Test
    fun aFloatingBoardsBackspaceDrawsItsMarksWhereTheyAreSet() =
        assertRows(placements.flatMap { p -> p.boards.map { p to it } }, { (p, board) -> "$board, ${p.why}" }) { (p, board) ->
            for (d in listOf(2.0, 2.625, 2.75, 3.5)) {
                val k = d / Forms.DENSITY
                val e = Forms.env(board, Forms.floating.copy(width = Forms.floating.width * k, height = Forms.floating.height * k, density = d))
                val s = Forms.scene(board, p.at?.let { (up, down) -> e.copy(marks = e.marks.copy(upAt = up, downAt = down)) } ?: e)
                val icons = icons(s, "backspace").associate { it.name to it.box }
                assertEquals(p.marks(board) + "backspace", icons.keys, "at $d")
                if (!p.sides) continue
                val f = face(s, "backspace")
                icons["delete-sweep"]?.let { assertTrue(it.left > (f.left + f.right) / 2, "at $d: 清除 top right $it") }
                icons["restore"]?.let { assertTrue(it.right < (f.left + f.right) / 2, "at $d: 恢复 top left $it") }
            }
        }

    @Test
    fun aBackspaceDrawingAnotherIconPressedKeepsItsWholeSquareApart() {
        // the marks are placed once for every state: an icon the pressed key swaps in has other paths, so neither's count
        val e = Forms.env("number", Forms.block.copy(height = Forms.block.height * 26 / 30))
        val env = e.copy(marks = e.marks.copy(upAt = KeyMarks.At.Top, downAt = KeyMarks.At.Bottom))
        val t = Fixtures.materialLight
        val square = Theme(t.name, t.dark, t.version, t.colors, t.styles, t.fonts, mapOf("backspace" to "M0 0h24v24H0z"), t.picture)
        val pressed = Fixtures.theme("<style select=\"key[role=backspace]:pressed icon\" content=\"icon(delete-sweep)\"/>")
        val (paths, whole, swapped) = listOf(t, square, pressed).map { icons(Forms.scene("number", env, it), "backspace").map { i -> i.name to i.box } }
        assertEquals(whole, swapped)
        assertTrue(paths != whole, "the case: its paths and its square place them apart, $paths $whole")
    }

    @Test
    fun aFloatingBoardsBackspaceOneOverTheOtherKeepsBothItsIconsTheirClassOneSize() {
        for (d in listOf(2.0, 2.625, 2.75, 3.5)) for (board in listOf("qwerty", "k14", "k18", "zhuyin-nine", "number", "symbols")) {
            val k = d / Forms.DENSITY
            val e = Forms.env(board, Forms.floating.copy(width = Forms.floating.width * k, height = Forms.floating.height * k, density = d, marks = MarkSettings(upAt = KeyMarks.At.TopLeft, downAt = KeyMarks.At.BottomLeft)))
            val s = Forms.scene(board, e)
            val at = "$board at $d"
            val drawnIcons = icons(s, "backspace").associateBy { it.name }
            val icons = drawnIcons.mapValues { it.value.box }
            assertEquals(setOf("backspace", "delete-sweep", "restore"), icons.keys, at)
            val w = icons.getValue("backspace").width
            assertTrue(w >= 24 * d * (1 - KeyMarkYield.MAX_CLASS_SHRINK) - 0.01 && w <= 24 * d + 0.01, "the icon within its class's cap $at: $w")
            val (b, r) = ink(drawnIcons.getValue("backspace")) to ink(drawnIcons.getValue("restore"))
            assertTrue(b.left >= r.right || b.bottom <= r.top, "the icon clear of them $at: $b $r")
            assertEquals(icons.getValue("delete-sweep").width, icons.getValue("restore").width, at)
            assertTrue(icons.getValue("delete-sweep").width <= floor(Content.SHORTCUT_ICON_DP * d + 0.5) + 0.01, "no larger $at")
        }
    }

    @Test
    @Uat("KB-89")
    fun backspacesIconStaysWhereItIsBetweenMarksOnOppositeSides() {
        // between marks on opposite sides ⌫ stays where it is drawn without them and they give way (tightest: the number pad
        // at 矮, 26%); with one left out it may step straight away from the other, as from two on one side
        val none = KeyMarks.At.None
        val opposite = listOf(
            KeyMarks.At.Top to KeyMarks.At.Bottom, KeyMarks.At.Bottom to KeyMarks.At.Top,
            KeyMarks.At.TopRight to KeyMarks.At.BottomLeft, KeyMarks.At.TopLeft to KeyMarks.At.BottomRight,
        )
        val short = Forms.block.copy(height = Forms.block.height * 26 / 30)
        val forms = Forms.all + ("short" to short) + ("short-3.5" to short.copy(width = short.width * 3.5 / Forms.DENSITY, height = short.height * 3.5 / Forms.DENSITY, density = 3.5))
        for ((name, form) in forms) for (board in listOf("qwerty", "nine", "k14", "k18", "number", "symbols", "zhuyin", "zhuyin-nine", "stroke")) {
            val e = Forms.env(board, form)
            val alone = icons(Forms.scene(board, e.copy(marks = e.marks.copy(upAt = none, downAt = none))), "backspace").first { it.name == "backspace" }.box
            // landscape and 紧凑 draw 顶部 and 底部 in corners on one side
            for ((up, down) in opposite.filter { (up, _) -> up.corner != null || !(form.landscape || form.compact) }) {
                val at = "$board $name $up/$down"
                val drawn = icons(Forms.scene(board, e.copy(marks = e.marks.copy(upAt = up, downAt = down))), "backspace")
                val icon = drawn.first { it.name == "backspace" }.box
                val marks = drawn.filter { it.name != "backspace" }
                // each kept off the other's paths, not its square
                val ink = Icons.INK.getValue("backspace").of(icon)
                for (m in marks) {
                    val b = Icons.INK.getValue(m.name).of(m.box)
                    assertTrue(b.right <= ink.left || b.left >= ink.right || b.bottom <= ink.top || b.top >= ink.bottom, "$at: ${m.name} $b over $ink")
                }
                // ⌫'s paths are 18 of its 24 units down: at 矮 both are drawn over and under it
                if (board == "number" && name.startsWith("short") && up.corner == null) assertEquals(2, marks.size, "$at: ${marks.map { it.name }}")
                if (up.corner == null) assertEquals(alone.centerX, icon.centerX, 0.5, "$at: ⌫ aside, $alone to $icon")
                if (marks.size == 2) {
                    assertEquals(alone.centerX, icon.centerX, 0.5, "$at: ⌫ across, $alone to $icon")
                    assertEquals(alone.centerY, icon.centerY, 0.5, "$at: ⌫ up or down, $alone to $icon")
                }
            }
        }
    }
}
