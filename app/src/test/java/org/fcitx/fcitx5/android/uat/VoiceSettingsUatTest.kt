/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.keyboard.VoiceSensitivity
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 语音输入's settings as a talk reads them. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class VoiceSettingsUatTest : VoiceTapUat() {

    /** 灵敏度 to the platform's detector, 标点换成空格 to the run: pieces typed as said spaced, no end mark. */
    @Test
    @Uat("VO-86")
    fun theVoiceSettingsReachTheDetectorAndTheRun() {
        val keyboard = AppPrefs.getInstance().keyboard
        val (sensitivity, spaced) = keyboard.voiceSensitivity.getValue() to keyboard.voiceMarksAsSpaces.getValue()
        restore += { keyboard.voiceSensitivity.setValue(sensitivity) }
        restore += { keyboard.voiceMarksAsSpaces.setValue(spaced) }
        keyboard.voiceSensitivity.setValue(VoiceSensitivity.Higher)
        keyboard.voiceMarksAsSpaces.setValue(true)
        allowMicrophone()
        h.start(MULTI_LINE)
        tapMic()
        assertEquals(0.15f, voice.threshold)
        voice.heard("今天天气，")
        voice.heard("很好。")
        h.advance(100)
        tapMic()
        h.advance(100)
        assertEquals("今天天气 很好", text())
    }
}
