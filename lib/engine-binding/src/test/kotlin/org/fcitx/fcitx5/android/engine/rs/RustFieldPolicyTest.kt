/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.editing.FakeEditor
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the service may read of each kind of field, keep of it and tell the engine, as PRIVACY.md promises. */
class RustFieldPolicyTest {

    private val editing = RustEditing(FakeEditor())
    private val written = editing.written
    private val policy = editing.policy
    private val reads = mutableListOf<String>()

    private fun told(before: String?, after: String? = "") = checkNotNull(
        policy.told(before = { reads += "before"; before }, after = { reads += "after"; after }),
    ).let { it.before to it.cleared }

    @Test
    fun aSensitiveFieldIsNotReadAndNothingOfItIsKept() {
        policy.focusAnother("chat", password = false, sensitive = false)
        written.committed("你好")
        policy.focusAnother("incognito", password = false, sensitive = true)
        // not read, only told that what is there is not known
        assertEquals("" to false, told("密码"))
        assertTrue(reads.isEmpty())
        written.committed("秘密")
        policy.focusAnother("incognito", password = false, sensitive = false)
        assertEquals("" to false, told(""))
        policy.focusAnother("chat", password = false, sensitive = false)
        assertEquals("" to true, told(""))
    }

    @Test
    fun aMessageSentIsToldAsClearedNeverAsContext() {
        policy.focusAnother("chat", password = false, sensitive = false)
        assertEquals("nothing written there", "" to false, told(""))
        assertEquals("今天" to false, told("今天"))
        assertEquals("" to true, told(""))
        // text after the cursor: the start of a field, not an empty one
        written.committed("明天见")
        assertEquals("" to false, told("", after = "好"))
        assertEquals("" to false, told(""))
    }

    // an editor's own empty answer is said, a null (it would not say) is not, nor a sensitive field's
    @Test
    fun anEmptyFieldIsSaidOnlyWhereTheEditorAnswered() {
        policy.focusAnother("chat", password = false, sensitive = false)
        assertTrue(policy.told({ "" }, { "" })!!.said)
        assertFalse(policy.told({ null }, { "" })!!.said)
        policy.focusAnother("incognito", password = false, sensitive = true)
        assertFalse(policy.told({ "" }, { "" })!!.said)
    }

    @Test
    fun aFieldTheKeyboardCutIsNotCleared() {
        policy.focusAnother("chat", password = false, sensitive = false)
        written.committed("在吗")
        written.backspace(0, 2)
        assertEquals("" to false, told(""))
    }

    @Test
    fun anEditorThatWillNotSayTellsItIsNotKnownAndKeepsWhatWasWritten() {
        policy.focusAnother("chat", password = false, sensitive = false)
        written.committed("在吗")
        assertEquals("" to false, told(null))
        // nor will it say what follows the cursor: what was written stays for the next time
        assertEquals("" to false, told("", after = null))
        assertEquals("" to true, told(""))
    }

    @Test
    fun aPasswordIsNotReadNorKeptWhateverElseTheServiceSays() {
        policy.focusAnother("login", password = true, sensitive = false)
        assertTrue(policy.sensitive)
        assertEquals("" to false, told("hunter2"))
        assertTrue(reads.isEmpty())
        written.committed("hunter2")
        policy.focusAnother("login", password = false, sensitive = false)
        assertEquals("" to false, told(""))
    }

    // whether something written is held: an empty field told as cleared
    private fun held() = told("").second

    @Test
    fun whatIsWrittenIsHeldTillAsManyCodePointsAreDeleted() {
        policy.focusAnother("chat", password = false, sensitive = false)
        written.committed("好的😀")
        written.deleted(1)
        written.backspace(2, 2)
        // at the start of the text: nothing before the cursor to take
        written.backspace(0, 0)
        assertTrue(held())
        written.committed("好的")
        written.deleted(9)
        assertFalse(held())
        written.committed("好")
        assertTrue("deletions past the start are not owed", held())
    }

    @Test
    fun aPairCommittedHoldsWhatIsBeforeTheCursor() {
        policy.focusAnother("chat", password = false, sensitive = false)
        written.committed("（）", cursor = 1)
        written.deleted(1)
        assertFalse(held())
    }

    @Test
    fun onlyTheLastFewFieldsAreKept() {
        val fields = ('a'..'i').map(Char::toString)
        for (field in fields) {
            policy.focusAnother(field, password = false, sensitive = false)
            written.committed("1")
        }
        val kept = fields.map {
            policy.focusAnother(it, password = false, sensitive = false)
            held()
        }
        assertEquals(listOf(false) + List(8) { true }, kept)
    }
}
