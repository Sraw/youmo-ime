/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import kotlin.test.Test
import kotlin.test.assertEquals

// 展开候选's ⌫ goes where the keyboard it opens over has its own
class BackspaceTopTest {
    // the boards 展开候选 opens over (the symbols' panel has no ⌄)
    private val typing = listOf("qwerty", "nine", "k14", "k18", "luan17", "zhuyin", "zhuyin-nine", "stroke", "number")

    @Test
    @Uat("KB-132", "KB-137")
    fun theBoardsOfBackspaceOnTopAreTheNineKeysTheStrokesAndTheNumbersInEveryForm() {
        for ((name, form) in Forms.all) {
            val top = typing.filter { b -> Forms.scene(b, Forms.env(b, form)).backspaceOnTop }
            assertEquals(listOf("nine", "zhuyin-nine", "stroke", "number"), top, name)
        }
    }

    @Test
    fun aBoardOfNoBackspaceHasItNowhereOnTop() {
        assertEquals(false, Forms.scene("number-row", Forms.env("number-row", Forms.block)).backspaceOnTop)
    }

    @Test
    @Uat("KB-132")
    fun theColumnHasBackspaceFirstOverSuchABoardTheOthersInTheirOrderBelow() {
        for ((name, form) in Forms.all) {
            val order = { top: Boolean ->
                val env = Forms.env("expanded-side", form).let { it.copy(input = it.input.copy(underBackspaceOnTop = top)) }
                Forms.scene("expanded-side", env).keys.sortedBy { it.bounds.top }.map { it.id }
            }
            assertEquals(listOf("page-up", "page-down", "backspace", "enter"), order(false), name)
            assertEquals(listOf("backspace", "page-up", "page-down", "enter"), order(true), name)
        }
    }
}
