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

/** policy_door.rs's 改错后问要不要记住 through the binding: each argument read where Kotlin puts it, each answer its own; the rule is held by the board crate's tests. */
class RustVoiceAskTest {
    private val ask = RustVoiceAsk()

    private fun now(on: Boolean = true, sensitive: Boolean = false, started: Boolean = true) = RustVoiceAsk.Now(on, sensitive, started)

    private fun land(talk: Int, text: String, inField: Boolean = true): String? {
        assertEquals(RustVoiceAsk.Put.NONE, ask.voice(talk) { ask.putIn(text) })
        return ask.landed(talk, inField)
    }

    @Test
    fun aTalksTextIsHandedOverOnceAllOfItIsIn() {
        ask.began()
        val talk = ask.posting()
        assertEquals(talk, ask.talkNow)
        ask.posting()
        assertNull(land(talk, "我找"))
        assertNull(ask.ended())
        assertNull("another talk's", land(talk - 1, "旧"))
        assertEquals("我找徐静\uD842", land(talk, "徐静\uD842"))
        ask.began()
        assertNull(land(ask.posting(), "我", inField = false))
        assertNull("some of it dropped", ask.ended())
    }

    @Test
    fun whatGoesInIsReportedWhileTheEngineFollows() {
        assertEquals(RustVoiceAsk.Put.NONE, ask.putIn("字"))
        assertTrue(ask.told(now()))
        assertEquals(RustVoiceAsk.Put.REPORT, ask.putIn("字"))
        ask.began()
        assertEquals(RustVoiceAsk.Put.END, ask.putIn("字"))
        ask.reset()
        assertFalse(ask.told(now(on = false)))
        assertFalse(ask.told(now(sensitive = true)))
        assertEquals(listOf(true, false, false), listOf(RustVoiceAsk.asks(true, false), RustVoiceAsk.asks(false, false), RustVoiceAsk.asks(true, true)))
    }

    @Test
    fun theEnginesAnswerIsSaidWhereItWasAskedFor() {
        ask.told(now())
        val window = ask.window
        assertTrue(ask.replied(window, open = true, asked = true, now()))
        assertFalse(ask.replied(window, open = true, asked = false, now()))
        assertFalse(ask.replied(window + 1, open = true, asked = true, now()))
        assertFalse(ask.replied(window, open = true, asked = true, now(started = false)))
        assertFalse(ask.replied(window, open = true, asked = true, now(sensitive = true)))
        fun says(hint: Boolean, always: Boolean, hinted: Boolean, now: RustVoiceAsk.Now = now()) = ask.says(window, hint, always, hinted, now)
        assertEquals(RustVoiceAsk.Said.REMEMBER, says(hint = false, always = false, hinted = true))
        assertEquals(RustVoiceAsk.Said.ALWAYS, says(hint = false, always = true, hinted = false))
        assertEquals(RustVoiceAsk.Said.HINT, says(hint = true, always = false, hinted = false))
        assertNull(says(hint = true, always = false, hinted = true))
        assertNull(says(hint = false, always = false, hinted = false, now(on = false)))
        assertFalse(ask.replied(window, open = false, asked = true, now(started = false)))
        assertEquals("followed no more", RustVoiceAsk.Put.NONE, ask.putIn("字"))
    }

    @Test
    fun whatIsSaidOfAWordAddedOrNot() {
        assertEquals(RustVoiceAsk.Said.REMEMBERED, ask.after(added = true, always = false))
        assertEquals(RustVoiceAsk.Said.ALWAYS_DONE, ask.after(added = true, always = true))
        assertEquals(RustVoiceAsk.Said.FAILED, ask.after(added = false, always = true))
    }
}
