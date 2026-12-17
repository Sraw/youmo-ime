/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.assertRows
import org.junit.Assert.assertEquals
import org.junit.Test

/** At 1x unless said: the app keeps 120 dp, the rows 36 dp each, the rows winning. */
class KeyboardHeightCapTest {

    @Test
    fun aLayoutsRowsCountedByTheirHeights() = assertRows(
        "four rows alike: four" to { assertEquals(4.0, KeyboardHeightCap.rowUnits(listOf(1.0, 1.0, 1.0, 1.0)), 0.0) },
        "注音's five" to { assertEquals(5.0, KeyboardHeightCap.rowUnits(List(5) { 1.0 }), 0.0) },
        "a row half as tall is half a row" to { assertEquals(2.5, KeyboardHeightCap.rowUnits(listOf(1.0, 1.0, 0.5)), 0.0) },
        // a custom layout's thin row (LayoutReader: 0–4): not nine rows, a floor of 324 dp over any phone's room
        "four rows and a thin one: four and a half" to { assertEquals(4.5, KeyboardHeightCap.rowUnits(listOf(1.0, 1.0, 1.0, 1.0, 0.5)), 0.0) },
        "a row of nothing counts nothing" to { assertEquals(4.0, KeyboardHeightCap.rowUnits(listOf(1.0, 1.0, 1.0, 1.0, 0.0)), 0.0) },
        "the symbols' 1 and 3: the tall one's height" to { assertEquals(4.0 / 3, KeyboardHeightCap.rowUnits(listOf(1.0, 3.0)), 1e-9) },
        "none read: four" to { assertEquals(4.0, KeyboardHeightCap.rowUnits(emptyList()), 0.0) },
    )
}
