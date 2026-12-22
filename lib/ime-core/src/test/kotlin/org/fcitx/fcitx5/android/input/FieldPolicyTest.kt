/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.editing.ContextMemory
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** What the service may read of each kind of field, keep of it and tell the engine, as PRIVACY.md promises. */
class FieldPolicyTest {

    private val memory = ContextMemory()
    private val policy = FieldPolicy(memory)
    private val reads = mutableListOf<String>()

    private fun context(now: Long, before: String?, after: String? = "") = policy.context(
        now,
        before = { reads += "before"; before },
        after = { reads += "after"; after },
    )

    @Test
    fun aSensitiveFieldIsNotReadAndNothingOfItIsKept() {
        policy.focusAnother("chat", password = false, sensitive = false)
        memory.committed("你好", now = 0)
        policy.focusAnother("incognito", password = false, sensitive = true)
        // not read, only told that what is there is not known
        assertEquals("", context(1, "密码"))
        assertTrue(reads.isEmpty())
        // what is typed there is not kept as the field's, nor as the chat's
        memory.committed("秘密", now = 2)
        policy.focusAnother("incognito", password = false, sensitive = false)
        assertEquals("", context(3, ""))
        policy.focusAnother("chat", password = false, sensitive = false)
        assertEquals("你好", context(4, ""))
    }

    @Test
    fun anOrdinaryFieldIsReadAndItsTextTheContext() {
        policy.focusAnother("chat", password = false, sensitive = false)
        assertEquals("今天", context(0, "今天"))
        // something before the cursor: what follows it is not asked
        assertEquals(listOf("before"), reads)
    }

    @Test
    fun anEmptyFieldIsAskedWhatFollowsOnlyWhenSomethingFreshIsRemembered() {
        policy.focusAnother("chat", password = false, sensitive = false)
        assertEquals("", context(0, ""))
        assertEquals(listOf("before"), reads)
        memory.committed("明天见", now = 1)
        reads.clear()
        assertEquals("明天见", context(2, "", after = ""))
        assertEquals(listOf("before", "after"), reads)
        // text after the cursor: the start of a field, not an empty one
        assertEquals("", context(4, "", after = "好"))
    }

    // an editor's own empty answer is said, a null (it would not say) is not, nor a sensitive field's
    @Test
    fun anEmptyFieldIsSaidOnlyWhereTheEditorAnswered() {
        policy.focusAnother("chat", password = false, sensitive = false)
        assertTrue(policy.told(1, { "" }, { "" })!!.said)
        assertFalse(policy.told(2, { null }, { "" })!!.said)
        policy.focusAnother("incognito", password = false, sensitive = true)
        assertFalse(policy.told(3, { "" }, { "" })!!.said)
    }

    @Test
    fun aFieldEmptiedLongAfterItWasWrittenIsClearedAndOneTheKeyboardCutIsNot() {
        val late = ContextMemory.FRESH_MILLIS + 1
        for ((cut, cleared) in listOf(false to true, true to false)) {
            policy.focusAnother("chat", password = false, sensitive = false)
            memory.committed("在吗", now = 0)
            if (cut) memory.backspace(0, 2)
            val told = policy.told(late, { "" }, { "" })!!
            assertEquals("cut: $cut", "" to cleared, told.before to told.cleared)
        }
    }

    @Test
    fun anEditorThatWillNotSayTellsItIsNotKnownAndKeepsWhatWasWritten() {
        policy.focusAnother("chat", password = false, sensitive = false)
        memory.committed("在吗", now = 0)
        assertEquals("", context(1, null))
        // nor will it say what follows the cursor: what was written stays for the next time
        assertEquals("", context(2, "", after = null))
        assertEquals("在吗", context(3, ""))
    }

    @Test
    fun aPasswordIsNotReadNorKeptWhateverElseTheServiceSays() {
        policy.focusAnother("login", password = true, sensitive = false)
        assertTrue(policy.sensitive)
        assertEquals("", context(0, "hunter2"))
        assertTrue(reads.isEmpty())
        // what is typed there is not kept as the field's
        memory.committed("hunter2", now = 1)
        policy.focusAnother("login", password = false, sensitive = false)
        assertEquals("", context(2, ""))
    }
}
