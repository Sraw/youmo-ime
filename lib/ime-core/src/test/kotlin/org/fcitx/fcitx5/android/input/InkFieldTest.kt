/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

class InkFieldTest {
    private val ink = InkField()

    @Test
    fun anotherBoxIsToldOnlyByWhatWasReadForThisCharacter() {
        val first = ink.begins()
        assertFalse("not read yet", ink.other(3) { "xyz" })
        ink.read(first, "abc", 3)
        assertTrue(ink.other(3) { "xyz" })
        assertFalse(ink.other(3) { "abc" })
        assertFalse("the cursor moved since", ink.other(4) { "abcd" })
        assertFalse("the editor does not answer", ink.other(3) { null })
        ink.begins()
        assertFalse("the next character", ink.other(3) { "abd" })
        ink.read(first, "abc", 3)
        assertFalse("the first one's, late", ink.other(3) { "abd" })
    }

    @Test
    fun aBoxLeftIsForgottenWithWhatWasStillBeingRead() {
        ink.read(ink.begins(), "abc", 3)
        ink.ends()
        assertFalse(ink.known)
        val asked = ink.begins()
        ink.ends()
        ink.read(asked, "abc", 3)
        assertFalse("the box before's, late", ink.other(3) { "xyz" })
    }
}
