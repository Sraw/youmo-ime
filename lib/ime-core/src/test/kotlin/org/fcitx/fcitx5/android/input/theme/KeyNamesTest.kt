/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.theme

import org.fcitx.fcitx5.android.input.theme.LookFixtures.slice
import org.fcitx.fcitx5.android.scene.look.KeyFill
import org.fcitx.fcitx5.android.scene.look.KeyLabel
import org.fcitx.fcitx5.android.scene.look.KeyOverride
import org.fcitx.fcitx5.android.scene.look.KeyPressed
import org.fcitx.fcitx5.android.scene.look.KindStyle
import org.fcitx.fcitx5.android.scene.look.LookDefaults
import org.fcitx.fcitx5.android.scene.rules.KeyNames as SceneKeyNames
import org.junit.Assert.assertEquals
import org.junit.Test

class KeyNamesTest {

    @Test
    fun everySignAPadKeepsAsAKeyIsNamed() {
        // the rest are items of its scroll list, no keys
        assertEquals((0..9).map(Int::toString) + listOf("=", ".", "side"), KeyNames.POSITIONS.getValue("number"))
    }

    private val keys = LookDefaults.KEYS.copy(
        function = KindStyle(KeyFill.Color, KeyPressed.Image(slice("fn-down.png"))),
        overrides = mapOf(
            "qwerty/q" to KeyOverride(KeyFill.Image(slice("q.png")), null, KeyLabel.Hide),
            "*/backspace" to KeyOverride(KeyFill.Image(slice("bs.png")), KeyPressed.Color(7), KeyLabel.Hide),
            "nine/backspace" to KeyOverride(null, KeyPressed.Color(8), KeyLabel.Show),
            "zhuyin/q" to KeyOverride(KeyFill.Image(slice("zq.png")), null, KeyLabel.Show),
            "k20/r1c1" to KeyOverride(KeyFill.Image(slice("new.png")), null, KeyLabel.Show),
        ),
    )

    @Test
    fun aBoardDecodesItsOwnImagesOnly() {
        assertEquals(
            setOf(slice("fn-down.png"), slice("bs.png"), slice("q.png")),
            KeyStyleResolver.imagesOn(keys, "qwerty", KeyNames.POSITIONS.getValue("qwerty") + SceneKeyNames.ROLES),
        )
        assertEquals(setOf(slice("fn-down.png"), slice("zq.png")), KeyStyleResolver.imagesOn(keys, "zhuyin", listOf("q")))
        // a name no board has does nothing to the others
        assertEquals(setOf(slice("fn-down.png"), slice("bs.png")), KeyStyleResolver.imagesOn(keys, "nine", listOf("backspace", "2")))
        // a keyboard of no board name (the number row): the kinds' and its roles', no board's own
        assertEquals(setOf(slice("fn-down.png"), slice("bs.png")), KeyStyleResolver.imagesOn(keys, null, listOf("backspace", "q")))
    }

    @Test
    fun keyImagesOverBudgetAreDecodedSmaller() {
        val small = listOf(KeyImageBudget.Image("a", 100, 150), KeyImageBudget.Image("b", 100, 150))
        assertEquals(2L * 100 * 150 * 4, KeyImageBudget.bytes(small))
        assertEquals(1, KeyImageBudget.sampleSize(small))
        // the same file twice counts once
        assertEquals(100L * 150 * 4, KeyImageBudget.bytes(listOf(small[0], small[0])))
        // 52 of 300×300 (18.7 MB): halved, 4.7 MB
        val big = (1..52).map { KeyImageBudget.Image("k$it", 300, 300) }
        assertEquals(2, KeyImageBudget.sampleSize(big))
        assertEquals(52L * 150 * 150 * 4, KeyImageBudget.bytes(big, 2))
        assertEquals(4, KeyImageBudget.sampleSize(big, limit = 52L * 150 * 150 * 4 - 1))
        // never under a pixel a side
        assertEquals(4L, KeyImageBudget.bytes(listOf(KeyImageBudget.Image("t", 1, 1)), 8))
    }
}
