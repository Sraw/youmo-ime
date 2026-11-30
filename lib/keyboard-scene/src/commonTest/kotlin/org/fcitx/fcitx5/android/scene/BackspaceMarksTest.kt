/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// ⌫'s two marks on the floating boards: which are drawn where they are set (ContentTest is long enough)
class BackspaceMarksTest {
    private fun icons(s: Scene, id: String) = s.keys.first { it.id == id }.ops(false).filterIsInstance<Op.Icon>()

    private fun face(s: Scene, id: String) = (s.keys.first { it.id == id }.shape as Shape.Rect).box

    @Test
    fun aFloatingBoardsBackspaceAtTheDefaultsSideBySideOnTop() {
        // 上滑 右上, 下滑 左上 (the defaults): ⌫'s 清除 and 恢复 side by side on top beside its icon. The narrow ⌫s
        // of floating 大千, 注音九键 and 手写 have no room for both after the icons' class (6%) and the marks' class
        // (to 0.875) are smaller, and leave them out as KeyMarkYield says (恢复 first, then 清除); the swipes work
        val drawn = mapOf(
            "qwerty" to setOf("delete-sweep", "restore"),
            "k14" to setOf("delete-sweep", "restore"),
            "k18" to setOf("delete-sweep", "restore"),
            "nine" to setOf("delete-sweep", "restore"),
            "number" to setOf("delete-sweep", "restore"),
            "symbols" to setOf("delete-sweep", "restore"),
            "zhuyin" to setOf("delete-sweep"),
            "zhuyin-nine" to emptySet(),
        )
        for (d in listOf(2.0, 2.625, 2.75, 3.5)) for ((board, marks) in drawn) {
            val k = d / Forms.DENSITY
            val e = Forms.env(board, Forms.floating.copy(width = Forms.floating.width * k, height = Forms.floating.height * k, density = d))
            val s = Forms.scene(board, e)
            val icons = icons(s, "backspace").associate { it.name to it.box }
            assertEquals(marks + "backspace", icons.keys, "$board at $d")
            val f = face(s, "backspace")
            icons["delete-sweep"]?.let { assertTrue(it.left > (f.left + f.right) / 2, "$board at $d: 清除 top right $it") }
            icons["restore"]?.let { assertTrue(it.right < (f.left + f.right) / 2, "$board at $d: 恢复 top left $it") }
        }
    }

    @Test
    fun aFloatingBoardsBackspaceDrawsBothWithTheDownOneBelow() {
        // docs/keyboard.md's advice: 下滑 at 右下, and every floating board draws both of ⌫'s marks (at 左下 恢复
        // meets ⌫'s icon on its left and is left out on most of them, so the docs name 右下 alone)
        val down = KeyMarks.At.BottomRight
        for (d in listOf(2.0, 2.625, 2.75, 3.5)) {
            for (board in listOf("qwerty", "k14", "k18", "nine", "number", "symbols", "zhuyin", "zhuyin-nine")) {
                val k = d / Forms.DENSITY
                val e = Forms.env(board, Forms.floating.copy(width = Forms.floating.width * k, height = Forms.floating.height * k, density = d))
                val s = Forms.scene(board, e.copy(marks = e.marks.copy(upAt = KeyMarks.At.TopRight, downAt = down)))
                assertEquals(setOf("backspace", "delete-sweep", "restore"), icons(s, "backspace").map { it.name }.toSet(), "$board at $d")
            }
        }
    }

    @Test
    fun backspacesIconStaysWhereItIsBetweenMarksOnOppositeSides() {
        // 清除 at 顶部 and 恢复 at 底部 on the number pad at 矮 (26%) shoved ⌫ 17 dp aside. Between marks on opposite
        // sides it stays where it is drawn without them and they give way; with one left out it may step straight away
        // from the other, as from two on one side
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
                for (m in marks) {
                    val b = m.box
                    assertTrue(b.right <= icon.left || b.left >= icon.right || b.bottom <= icon.top || b.top >= icon.bottom, "$at: ${m.name} $b over $icon")
                }
                if (up.corner == null) assertEquals(alone.centerX, icon.centerX, 0.5, "$at: ⌫ aside, $alone to $icon")
                if (marks.size == 2) {
                    assertEquals(alone.centerX, icon.centerX, 0.5, "$at: ⌫ across, $alone to $icon")
                    assertEquals(alone.centerY, icon.centerY, 0.5, "$at: ⌫ up or down, $alone to $icon")
                }
            }
        }
    }
}
