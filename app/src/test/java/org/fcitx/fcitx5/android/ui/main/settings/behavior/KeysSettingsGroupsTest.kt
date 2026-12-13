/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config

/** 按键: the two pages it opens on top, then three groups; voice's rows are 语音输入's. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class KeysSettingsGroupsTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @Before
    fun bothPacks() {
        TestShelves.use()
    }

    @After
    fun close() = st.close()

    private val rows = listOf(
        R.string.long_press_characters, R.string.toolbar_buttons,
        R.string.section_key_face, R.string.popup_on_key_press, R.string.letter_case,
        R.string.section_long_press_swipe, R.string.keyboard_long_press_delay,
        R.string.swipe_up, R.string.swipe_up_position, R.string.swipe_down, R.string.swipe_down_position, R.string.swipe_guard_typing,
        R.string.section_space, R.string.space_long_press_behavior, R.string.space_swipe_move_cursor, R.string.show_lang_switch_key,
    )

    private fun theGroupsInOrder() {
        st.open(SettingsRoute.Keys)
        assertEquals(rows.map { st.s(it) }, st.titles())
        val keyboard = AppPrefs.getInstance().keyboard
        val voice = listOf(keyboard.voicePausePlayback.key, keyboard.voiceEndMark.key, VoiceSettingsFragment.ENGINE_KEY, VoiceSettingsFragment.WRITING_KEY)
        val keys = st.preferences().mapNotNull { it.key }
        assertTrue("$keys", voice.none { it in keys })
    }

    @Test
    fun inChineseTheLinksOnTopThenThreeGroups() = theGroupsInOrder()

    @Test
    @Config(qualifiers = "en-w393dp-h851dp-port-440dpi")
    fun inEnglishTheSame() = theGroupsInOrder()
}
