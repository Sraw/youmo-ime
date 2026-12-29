/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.rules

import org.fcitx.fcitx5.android.scene.rules.KeyMarks.At
import org.fcitx.fcitx5.android.scene.rules.KeyMarks.Spots
import kotlin.test.Test
import kotlin.test.assertEquals

class KeyMarksTest {
    @Test
    fun twoInOnePlaceTheSymbolYields() {
        assertEquals(Spots(At.TopRight, At.TopLeft), KeyMarks.settled(At.TopRight, At.TopLeft), "apart: as set")
        val yielded = mapOf(
            At.TopRight to At.BottomRight, At.BottomRight to At.TopRight, At.TopLeft to At.BottomLeft, At.BottomLeft to At.TopLeft,
            At.Top to At.TopRight, At.Bottom to At.TopRight, At.None to At.None,
        )
        for ((at, to) in yielded) assertEquals(Spots(to, at), KeyMarks.settled(at, at))
    }
}
