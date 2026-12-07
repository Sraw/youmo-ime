/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.session

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

class HabitOrderReadingsTest {

    // a paste past 65536 keys is read, uncached, rather than thrown on
    @Test
    fun aPlacePast65536KeysIsReadUncached() {
        val r = HabitOrder.Readings()
        var reads = 0
        repeat(2) { assertTrue(r.along(70_000, 70_001, 1) { reads++; true }) }
        assertEquals("not kept", 2, reads)
        repeat(2) { r.reading(1, 70_000, 1) { reads++; null } }
        assertEquals(4, reads)
        assertEquals("nothing cached past the places", 0, r.read)
        repeat(2) { r.reading(1, 2, 1) { reads++; null } }
        assertEquals("kept below them", 5, reads)
        assertEquals(1, r.read)
    }
}
