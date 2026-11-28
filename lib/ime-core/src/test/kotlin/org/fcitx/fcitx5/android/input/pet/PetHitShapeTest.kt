/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.pet

import org.fcitx.fcitx5.android.input.pet.PetHitShape.Cells
import org.junit.Assert.assertEquals
import org.junit.Test

class PetHitShapeTest {

    private fun shape(vararg rows: String) = PetHitShape.of(rows[0].length, rows.size) { c, r -> rows[r][c] == '#' }

    @Test
    fun runsAndTheSameRunBelowMerged() {
        assertEquals(
            listOf(Cells(1, 0, 3, 1), Cells(0, 1, 4, 3), Cells(0, 3, 1, 4), Cells(3, 3, 4, 4)),
            shape(
                ".##.",
                "####",
                "####",
                "#..#",
            ),
        )
        assertEquals(emptyList<Cells>(), shape("...", "..."))
        assertEquals(listOf(Cells(0, 0, 2, 2)), shape("##", "##"))
    }
}
