/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.pinyin

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertParity
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import kotlin.math.roundToLong

/** What the engine is told of a tap: where it fell on its key, and the keys around. */
class KeyBoxesTest {

    private fun keys(height: Float, vararg rows: Triple<String, Float, Float>) = KeyBoxes(
        rows.flatMapIndexed { r, (chars, left, width) ->
            chars.mapIndexed { i, c -> c to KeyBoxes.Box(left + i * width, r * height, left + (i + 1) * width, (r + 1) * height) }
        }.toMap(),
    )

    private val qwerty = keys(56f, Triple("qwertyuiop", 0f, 40f), Triple("asdfghjkl", 20f, 40f), Triple("zxcvbnm", 60f, 40f))
    private val nine = keys(56f, Triple("23", 152f, 88f), Triple("456", 64f, 88f), Triple("789", 64f, 88f))

    private fun around(keys: KeyBoxes, c: Char) = checkNotNull(keys.touch(c, 0f, 0f)).near

    @Test
    @Uat("PY-156")
    fun theKeysAroundAKeyAreThoseBesideItAndThoseAboveAndBelowOverlappingIt() {
        assertEquals("fhtyv".toSet(), around(qwerty, 'g').map { it.char }.toSet())
        assertEquals("bmj".toSet(), around(qwerty, 'n').map { it.char }.toSet())
        assertEquals("aw".toSet(), around(qwerty, 'q').map { it.char }.toSet())
        // the nine keys: no 1 nor 0 among them; 9 has 6 above and 8 beside
        assertEquals("68".toSet(), around(nine, '9').map { it.char }.toSet())
        val apart = KeyBoxes(mapOf('a' to KeyBoxes.Box(0f, 0f, 30f, 50f), 'b' to KeyBoxes.Box(36f, 0f, 66f, 50f)))
        assertEquals(listOf('b'), around(apart, 'a').map { it.char })
        val n = around(qwerty, 'g').first { it.char == 'h' }
        assertEquals(1f, n.nx, 1e-4f)
        assertEquals(0f, n.ny, 1e-4f)
        // x two rows high is in both rows; the rows stay above and below each other
        val box = { col: Int, row: Int, rows: Int -> KeyBoxes.Box(col * 40f, row * 50f, (col + 1) * 40f, (row + rows) * 50f) }
        val tall = KeyBoxes(
            mapOf(
                'a' to box(0, 0, 1), 'b' to box(1, 0, 1), 'c' to box(2, 0, 1),
                'd' to box(0, 1, 1), 'e' to box(1, 1, 1), 'x' to box(2, 1, 2),
                'f' to box(0, 2, 1), 'g' to box(1, 2, 1),
            ),
        )
        assertEquals("ceg".toSet(), around(tall, 'x').map { it.char }.toSet())
        assertEquals("bdgx".toSet(), around(tall, 'e').map { it.char }.toSet())
        assertEquals("efx".toSet(), around(tall, 'g').map { it.char }.toSet())
        assertEquals("ace".toSet(), around(tall, 'b').map { it.char }.toSet())
    }

    // the gap between halves is too far to be read
    @Test
    fun aKeyOnBothHalvesHasTheNeighboursOfTheCopyTapped() {
        val box = { x: Float -> KeyBoxes.Box(x, 0f, x + 40f, 56f) }
        val keys = listOf('f' to box(0f), 'g' to box(40f), 'g' to box(200f), 'h' to box(240f))
        val left = KeyBoxes.touch(keys, 1, 79f, 28f)!!
        assertEquals(-1f, left.near('f')!!.nx, 1e-6f)
        val right = KeyBoxes.touch(keys, 2, 230f, 28f)!!
        assertEquals(1f, right.near('h')!!.nx, 1e-6f)
        assertEquals(0.25f, right.dx, 1e-6f)
        assertNull(KeyBoxes.touch(keys, 4, 0f, 0f))
    }

    // iPhone and HarmonyOS tell a tap by Rust's
    @Test
    fun aTapIsToldAsTheOtherPlatformsTellIt() = assertParity("touch/key-boxes") { fields ->
        val keys = fields[0].split(';').map { key ->
            val at = key.drop(2).split(' ').map(String::toFloat)
            key[0] to KeyBoxes.Box(at[0], at[1], at[2], at[3])
        }
        val (hit, x, y) = fields.drop(1)
        fun said(vararg v: Float) = v.joinToString(" ") { "${(it.toDouble() * 10_000).roundToLong()}" }
        KeyBoxes.touch(keys, hit.toInt(), x.toFloat(), y.toFloat())?.let { t ->
            listOf(said(t.dx, t.dy, t.widthDp, t.heightDp)) + t.near.map { "${it.char} ${said(it.nx, it.ny, it.nw, it.nh)}" }
        } ?: listOf("-")
    }
}
