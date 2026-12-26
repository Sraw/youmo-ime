/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

/** A tap on the code row puts the cursor where it is in the code: one off is a key off, unseen. */
class RustCodeRowTest {

    @Test
    fun aTapIsThePlaceInTheCodeItLandsOn() = assertRows(
        "a tap is the place in the code" to {
            assertEquals(2, RustCodeRow.tapAt(2, cursor = -1, aux = 0, preedit = "nihao"))
            assertEquals(5, RustCodeRow.tapAt(5, cursor = -1, aux = 0, preedit = "nihao"))
        },
        "the cursor drawn is no character of the code" to {
            // ni|hao
            assertEquals(2, RustCodeRow.tapAt(2, cursor = 2, aux = 0, preedit = "nihao"))
            assertEquals(2, RustCodeRow.tapAt(3, cursor = 2, aux = 0, preedit = "nihao"))
            assertEquals(3, RustCodeRow.tapAt(4, cursor = 2, aux = 0, preedit = "nihao"))
            assertEquals(5, RustCodeRow.tapAt(6, cursor = 2, aux = 0, preedit = "nihao"))
        },
        "the aux before the code is no part of it" to {
            // [拼]ni|hao
            assertEquals(0, RustCodeRow.tapAt(1, cursor = 5, aux = 3, preedit = "nihao"))
            assertEquals(2, RustCodeRow.tapAt(5, cursor = 5, aux = 3, preedit = "nihao"))
            assertEquals(2, RustCodeRow.tapAt(6, cursor = 5, aux = 3, preedit = "nihao"))
            assertEquals(3, RustCodeRow.tapAt(7, cursor = 5, aux = 3, preedit = "nihao"))
        },
        "a tap on the aux after the code or past its end is its end" to {
            // nihao  ni'hao
            assertEquals(5, RustCodeRow.tapAt(9, cursor = -1, aux = 0, preedit = "nihao"))
            assertEquals(5, RustCodeRow.tapAt(40, cursor = 2, aux = 0, preedit = "nihao"))
        },
        "a tap inside a surrogate pair is after its character" to {
            // a😀b, the tap between the emoji's two halves: the cursor never splits a character
            assertEquals(2, RustCodeRow.tapAt(2, cursor = -1, aux = 0, preedit = "a\uD83D\uDE00b"))
        },
        "the cursor is in code points the tap in UTF-16 units" to {
            val preedit = "a\uD83D\uDE00b"
            assertEquals(1, RustCodeRow.tapAt(1, cursor = -1, aux = 0, preedit = preedit))
            assertEquals(2, RustCodeRow.tapAt(3, cursor = -1, aux = 0, preedit = preedit))
            assertEquals(3, RustCodeRow.tapAt(4, cursor = -1, aux = 0, preedit = preedit))
            // a😀|b
            assertEquals(2, RustCodeRow.tapAt(4, cursor = 3, aux = 0, preedit = preedit))
        },
    )
}
