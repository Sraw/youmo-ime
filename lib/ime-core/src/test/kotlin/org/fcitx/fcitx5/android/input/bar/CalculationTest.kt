/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class CalculationTest {

    // the field is read after a write that may end a sum only, not after every word
    @Test
    fun aWriteEndingInADigitABracketAPercentOrAnEqualsMayEndASum() {
        for (written in listOf("3", "12", "３", ")", "）", "%", "％", "=", "＝", "价格3")) assertTrue(written, Calculation.mayEnd(written))
        for (written in listOf("", "+", "你好", "a", " ", "3 ", ".")) assertFalse(written, Calculation.mayEnd(written))
    }

    @Test
    fun theSumWrittenOutIsTheSumThenWhatIsAppended() {
        assertEquals("3+3=6", Calculation.Worked("6", "3+3", "=6").written)
        assertEquals("12*3.5=42", Calculation.Worked("42", "12*3.5=", "42").written)
    }
}
