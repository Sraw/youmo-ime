/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.runtime.UserWord.Kind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test

/** Voice and the user's words as the deterministic chain: what a stream listens for and never types; whether it is heard is acoustics. */
class VoiceUatTest {

    private val lan = UserWord("澜境花园", "lan jing hua yuan", Kind.ADDED)

    private fun listened(vararg words: UserWord, habits: Boolean = true) = VoiceHotwords.ofUser(words.toList()).withHabits(habits).hotwords.split('/').filter { it.isNotEmpty() }

    @Test
    @Uat("VO-14")
    fun aWordAddedByHandIsListenedForHardest() {
        assertEquals(listOf("澜 境 花 园 :${VoiceHotwords.ADDED_SCORE}"), listened(lan))
    }

    @Test
    @Uat("VO-17")
    fun onlyTheWordAddedIsListenedFor() {
        // the stream gets 澜境花园 alone: nothing for 今天天气很好 or 你好 to be bent towards
        val heard = listened(lan)
        assertEquals(1, heard.size)
        assertFalse(heard.toString(), heard.any { "天" in it || "你" in it })
    }

    @Test
    @Uat("VO-18")
    fun anImportedWordIsNotListenedForTillAddedByHand() {
        // an imported word is no user word (EnginesImportTest's); a word added by hand is listened for at the bonus that hears it
        assertEquals(listOf("澜 境 花 园 :${VoiceHotwords.ADDED_SCORE}"), listened(lan))
    }

    @Test
    @Uat("VO-20")
    fun aNameTypedTwiceIsListenedFor() {
        // typed twice by pinyin it is the user's: listened for, at the everyday bonus
        assertEquals(listOf("汪 小 明"), listened(UserWord("汪小明", "wang xiao ming", Kind.LEARNED, 2f)))
    }

    @Test
    @Uat("VO-21")
    fun aWordBlockedIsNotListenedFor() {
        val blocked = VoiceHotwords.ofUser(listOf(UserWord("汪小明", "wang xiao ming", Kind.BLOCKED)))
        assertEquals("", blocked.hotwords)
        assertEquals(listOf("汪小明"), blocked.blockedWords)
    }

    @Test
    @Uat("VO-22")
    fun habitsOffListensForNoneOfTheirs() {
        val wang = UserWord("汪小明", "wang xiao ming", Kind.LEARNED, 2f)
        assertEquals(emptyList<String>(), listened(wang, habits = false))
        // words read while it was on, used after it went off: theirs dropped too
        assertEquals("", VoiceHotwords.ofUser(listOf(wang)).withHabits(false).hotwords)
        assertTrue(listened(wang).isNotEmpty())
    }
}
