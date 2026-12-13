/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.InputFeedbacks.InputFeedbackMode
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The toolbar's 按键音 and 振动: the settings page's switches, flipped from the bar and said. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class FeedbackButtonsUatTest {

    @get:Rule
    val prefs = PrefsRule()

    private var harness: KeyboardHarness? = null

    @After
    fun close() {
        harness?.close()
    }

    private val keyboard get() = AppPrefs.getInstance().keyboard

    private fun s(id: Int) = harness!!.service.getString(id)

    @Test
    @Uat("TB-370")
    fun theBarsSoundAndVibrationFlipTheSettingsAndSaySo() {
        val toolbar = AppPrefs.getInstance().internal.toolbarButtons
        toolbar.setValue("key_sound,vibration,|,emoji,hide")
        val h = KeyboardHarness().also { harness = it }.start()
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.relayout()
        assertEquals(InputFeedbackMode.FollowingSystem, keyboard.soundOnKeyPress.getValue())
        // 跟随系统 is on: the first tap turns it off
        h.tap(h.described(s(R.string.key_sound_on)))
        assertEquals(InputFeedbackMode.Disabled, keyboard.soundOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.key_sound_off) in it) }
        h.described(s(R.string.key_sound_off))
        // and on again, whatever the system's says
        h.tap(h.described(s(R.string.key_sound_off)))
        assertEquals(InputFeedbackMode.Enabled, keyboard.soundOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.key_sound_on) in it) }
        h.tap(h.described(s(R.string.vibration_on)))
        assertEquals(InputFeedbackMode.Disabled, keyboard.hapticOnKeyPress.getValue())
        h.noticeTexts().let { assertTrue(it.toString(), s(R.string.vibration_off) in it) }
        h.described(s(R.string.vibration_off))
    }
}
