/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** A queued context read is made only while still the last asked, and never in another field: a password's would reach the engine. */
class ContextReadsTest {

    private val reads = ContextReads()

    @Test
    fun ofABurstOnlyTheLastReadIsMade() {
        val first = reads.ask()
        val second = reads.ask()
        assertFalse(reads.isLatest(first))
        assertTrue(reads.isLatest(second))
        // a read made at once, as the input starts, still drops one queued before it
        reads.ask()
        assertFalse(reads.isLatest(second))
    }

    @Test
    fun aReadAskedForBeforeTheInputStartedOrFinishedIsNotMade() {
        val queued = reads.ask()
        reads.forget()
        assertFalse("finished", reads.isLatest(queued))
        val next = reads.ask()
        reads.forget()
        assertFalse("started again", reads.isLatest(next))
        assertTrue(reads.isLatest(reads.ask()))
    }

    @Test
    fun anotherTextIsToldOnlyByWhatWasReadThere() {
        assertFalse("nothing read", reads.otherText(3) { "xyz" })
        reads.read("abc", 3)
        assertTrue(reads.otherText(3) { "xyz" })
        assertFalse(reads.otherText(3) { "abc" })
        assertFalse("the cursor reported since, its text not read yet", reads.otherText(4) { "abcd" })
        assertFalse("the editor does not answer", reads.otherText(3) { null })
        reads.forget()
        assertFalse("another field's", reads.otherText(3) { "xyz" })
    }
}
