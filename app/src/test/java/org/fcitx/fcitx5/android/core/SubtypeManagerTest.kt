/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.view.inputmethod.InputMethodSubtype.InputMethodSubtypeBuilder
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner

@RunWith(RobolectricTestRunner::class)
class SubtypeManagerTest {

    @Test
    fun aSubtypeOfOursReadsAsItsInputMethod() {
        val subtype = InputMethodSubtypeBuilder().setSubtypeExtraValue("engine-pinyin").build()
        assertEquals("engine-pinyin", SubtypeManager.inputMethodOf(subtype))
    }

    @Test
    fun theSystemsSubtypeReadsAsNoInputMethodNotTheKeyboard() {
        assertNull(SubtypeManager.inputMethodOf(InputMethodSubtypeBuilder().build()))
    }

    @Test
    fun anOlderVersionsSubtypeIsClearedTheManifestsOneAloneIsNot() {
        val manifests = InputMethodSubtypeBuilder().setSubtypeMode("keyboard").build()
        val older = InputMethodSubtypeBuilder().setSubtypeExtraValue("engine-pinyin").setSubtypeMode("keyboard").build()
        assertFalse(SubtypeManager.addedBefore(listOf(manifests)))
        assertTrue(SubtypeManager.addedBefore(listOf(manifests, older)))
        assertFalse(SubtypeManager.addedBefore(emptyList()))
    }
}
