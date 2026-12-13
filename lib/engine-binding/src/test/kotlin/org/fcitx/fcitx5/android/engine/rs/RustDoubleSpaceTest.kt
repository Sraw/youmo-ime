/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

/** keys_door.rs's op 29 through the binding: each sub-op's arguments read in the order Kotlin packs them. */
class RustDoubleSpaceTest {
    @Test
    fun aQuickPairInChineseIsOneAndTheRestAreNot() {
        assertTrue(RustDoubleSpace.twice(120, on = true, english = false, rawKeys = false))
        assertFalse(RustDoubleSpace.twice(-1, on = true, english = false, rawKeys = false))
        assertFalse(RustDoubleSpace.twice(5_000, on = true, english = false, rawKeys = false))
        assertFalse(RustDoubleSpace.twice(120, on = true, english = true, rawKeys = false))
        assertFalse(RustDoubleSpace.twice(120, on = true, english = false, rawKeys = true))
        assertFalse(RustDoubleSpace.twice(120, on = false, english = false, rawKeys = false))
    }

    @Test
    fun theSecondReplacesTheFirstsSpaceOrTypesAfterACommit() {
        assertEquals(RustDoubleSpace.Second.Replace, RustDoubleSpace.second(false, ' '))
        assertEquals(RustDoubleSpace.Second.Type, RustDoubleSpace.second(false, '好'))
        assertEquals(RustDoubleSpace.Second.Space, RustDoubleSpace.second(true, ' '))
        assertEquals("。", RustDoubleSpace.text("FullStop"))
        assertEquals("？", RustDoubleSpace.text("Question"))
        assertNull(RustDoubleSpace.text("Off"))
    }
}
