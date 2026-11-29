/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.os.Looper
import androidx.navigation.fragment.NavHostFragment
import androidx.navigation.fragment.findNavController
import androidx.preference.Preference
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.VoiceWritingFragment
import org.fcitx.fcitx5.android.ui.main.settings.search.SettingsIndex
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotEquals
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config

/** 按键's two voice rows the page adds after the managed ones: right under 语音输入时暂停播放, the links still last. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class KeysSettingsVoiceRowsTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    @Before
    fun bothPacks() {
        TestShelves.use()
    }

    @After
    fun close() {
        st.close()
        TestShelves.use()
    }

    private val rows = listOf(
        R.string.voice_pause_playback, R.string.voice_writing, R.string.voice_engine,
        R.string.space_swipe_move_cursor, R.string.show_lang_switch_key,
        R.string.long_press_characters, R.string.toolbar_buttons,
    )

    // a tie of orders falls to the titles, so the rows moved with the language
    private fun theRowsInOrder() {
        st.open(SettingsRoute.Keys)
        assertEquals(rows.map { st.s(it) }, st.titles().takeLast(rows.size))
    }

    @Test
    fun inChineseTheVoiceRowsFollowThePauseAndTheLinksStayLast() = theRowsInOrder()

    @Test
    @Config(qualifiers = "en-w393dp-h851dp-port-440dpi")
    fun inEnglishTheSame() = theRowsInOrder()

    private fun engineSaid() = st.pref(R.string.voice_engine).summary?.toString()

    @Test
    fun theEngineRowSaysThePackInAndAnotherOnceBack() {
        st.open(SettingsRoute.Keys)
        val line = VoiceFeature.engineLine(st.activity)
        assertNotEquals(st.s(R.string.voice_engine_none), line)
        until("the engine's line", { engineSaid() }, step = st::idle) { engineSaid() == line }
        st.leaveAndReturn { TestShelves.use(voice = false) }
        until("no voice pack said", { engineSaid() }, step = st::idle) { engineSaid() == st.s(R.string.voice_engine_none) }
    }

    // the page up and resumed, the main thread's next task not run: the read's line, posted from IO, not in yet
    private fun openedBeforeTheRead(): String? {
        (st.activity.supportFragmentManager.findFragmentById(R.id.nav_host_fragment) as NavHostFragment).navController.navigate(SettingsRoute.Keys)
        val looper = shadowOf(Looper.getMainLooper())
        fun engine() = (runCatching { st.page }.getOrNull() as? KeysSettingsFragment)?.takeIf { it.isResumed }
            ?.findPreference<Preference>(KeysSettingsFragment.ENGINE_KEY)
        repeat(MAX_TASKS) { if (engine() == null) looper.runOneTask() }
        return checkNotNull(engine()) { "按键 not opened" }.summary?.toString()
    }

    // its line comes off the main thread: till then the last one, not a row without a summary that grows, nor one
    // saying there is no pack while it is in
    @Test
    fun theEngineRowHasALineBeforeThePackIsRead() {
        KeysSettingsFragment.lastEngineLine = null
        val first = openedBeforeTheRead()
        assertFalse(first.isNullOrEmpty())
        assertNotEquals(st.s(R.string.voice_engine_none), first)
        val line = VoiceFeature.engineLine(st.activity)
        until("the engine's line", { engineSaid() }, step = st::idle) { engineSaid() == line }
        st.page.findNavController().popBackStack()
        st.idle()
        assertEquals(line, openedBeforeTheRead())
    }

    @Test
    fun theRowsOpenTheirPages() {
        st.open(SettingsRoute.Keys)
        st.pref(R.string.voice_writing).performClick()
        st.idle()
        assertTrue(st.page.toString(), st.page is VoiceWritingFragment)
        st.page.findNavController().popBackStack()
        st.idle()
        st.pref(R.string.voice_engine).performClick()
        st.idle()
        assertTrue(st.page.toString(), st.page is PacksFragment)
    }

    // the page adds it after the managed rows the index is built from
    @Test
    fun searchFindsTheEngineRowOnItsPage() {
        val found = SettingsIndex.build(st.activity).filter { it.title == st.s(R.string.voice_engine) && it.target.route == SettingsRoute.Keys }.map { it.target }
        assertEquals(listOf(SettingsIndex.Target(SettingsRoute.Keys, KeysSettingsFragment.ENGINE_KEY)), found)
        st.open(SettingsRoute.Keys)
        assertEquals(st.pref(R.string.voice_engine), (st.page as KeysSettingsFragment).findPreference<Preference>(KeysSettingsFragment.ENGINE_KEY))
    }

    private companion object {
        const val MAX_TASKS = 200
    }
}
