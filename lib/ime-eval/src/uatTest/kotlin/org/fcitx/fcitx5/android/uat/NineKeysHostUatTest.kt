/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.KeyStates as HostKeyStates
import org.fcitx.fcitx5.android.host.KeySyms
import org.fcitx.fcitx5.android.input.keyboard.PendingInputPolicy
import org.junit.Assert.assertEquals
import org.junit.Rule
import org.junit.Test

/** uat/03's nine keys, the host's half: what the keys T9UatTest sees sent make of the field, with the app's data. */
class NineKeysHostUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    private fun HostReplay.keypad(digits: String) {
        digits.forEach { key(KeySyms.KP_0 + (it - '0')) }
        pause()
    }

    @Test
    @Uat("T9-18", "T9-22", "T9-23")
    fun theNumberPadsDigitsAreTypedOrPick() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        keypad("23")
        expectText("23")
        expectPreedit("")
        backspace(2)
        expectText("")
        pinyinNine("64")
        val first = candidates.first()
        // 1 picks the first, as the full keyboard's: no digit
        keypad("1")
        expectText(first)
        expectPreedit("")
    }

    @Test
    @Uat("T9-22", "T9-23")
    fun aSwipedDigitGoesInAfterTheFirst() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        pinyinNine("64")
        val first = candidates.first()
        key(KeySyms.KP_0 + 2, HostKeyStates.VIRTUAL or HostKeyStates.PICKED)
        expectText(first + "2")
        expectPreedit("")
    }

    @Test
    fun resetPutsTheFirstCandidateIn() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        pinyinNine("64")
        val first = candidates.first()
        // what 符, a long press's letter and .com start with: what is typed resolved, then the engine's reset
        assertEquals(PendingInputPolicy.Resolution.SelectFirstCandidate, commitAndReset())
        pause()
        expectText(first)
        expectPreedit("")
    }

    @Test
    @Uat("T9-27")
    fun aMarkWhileTypingCommitsTheCandidateThenTheChineseMark() = with(HostReplay(im = InputMethodCatalog.PINYIN)) {
        pinyinNine("64")
        val first = candidates.first()
        type("!")
        expectText("$first！")
        expectPreedit("")
    }
}
