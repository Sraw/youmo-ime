/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones.Companion.ALWAYS
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones.Word
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Test

class VoiceHomophonesTest {

    private fun word(text: String, bonus: Float) = Word(text, List(text.length) { intArrayOf(it) }, bonus)

    @Test
    @Uat("VO-66")
    fun onlyTheAlwaysWordsStayHardReplacedBesideTheHotwordPrompt() {
        val h = VoiceHomophones(listOf(word("何芮", 1.5f), word("徐婧", ALWAYS), word("攻势", 1f), word("张林", ALWAYS)), setOf("徐静"), added = 2)
        val always = h.alwaysOnly()
        assertEquals(listOf("徐婧", "张林"), always.words.map { it.text })
        // of those kept, still the first ones added
        assertEquals(1, always.added)
        assertEquals("the user's own words never replaced all the same", setOf("徐静"), always.own)
        assertSame(always, always.alwaysOnly())
        assertTrue(VoiceHomophones(listOf(word("何芮", 1.5f)), emptySet(), added = 1).alwaysOnly().isEmpty)
    }
}
