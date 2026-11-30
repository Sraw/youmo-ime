/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.behavior.VoiceShelves
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.util.concurrent.atomic.AtomicInteger

/** The home page's 语音输入 row: what the page holds while voice runs, else why it does not, said anew as the pack changes. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class MainFragmentVoiceRowTest {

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

    private fun said() = st.pref(R.string.voice_settings).summary?.toString()

    @Test
    fun theRowSaysWhichVoiceOrWhyNone() {
        st.activity
        st.idle()
        assertEquals(st.s(R.string.home_voice_basic), said())
        // the pack gone while the page is open
        TestShelves.use(voice = false)
        until("no pack said", { said() }, step = st::idle) { said() == st.s(R.string.home_voice_missing) }
        VoiceFeature.funLoadsForTest = { true }
        PackStore.useShelf(VoiceShelves.enhanced())
        until("enhanced said", { said() }, step = st::idle) { said() == st.s(R.string.home_voice_enhanced) }
    }

    // its runtime not loading is known only after a read: said once read
    @Test
    fun anEnhancedPackWhoseRuntimeDoesNotLoadIsSaidSo() {
        VoiceFeature.funLoadsForTest = { false }
        PackStore.useShelf(VoiceShelves.enhanced())
        st.activity
        until("unloadable said", { said() }, step = st::idle) { said() == st.s(R.string.home_voice_fun_unloadable) }
    }

    // whether the library loads does not change in a process: asked once, not on each return
    @Test
    fun theRuntimeIsAskedOnceAProcess() {
        val asked = AtomicInteger()
        VoiceFeature.funLoadsForTest = { asked.incrementAndGet() > 0 }
        PackStore.useShelf(VoiceShelves.enhanced())
        st.activity
        until("enhanced said", { said() }, step = st::idle) { said() == st.s(R.string.home_voice_enhanced) && asked.get() == 1 }
        repeat(RETURNS) {
            st.leaveAndReturn()
            Thread.sleep(SETTLE_MS)
            st.idle()
        }
        assertEquals(1, asked.get())
        assertEquals(st.s(R.string.home_voice_enhanced), said())
    }

    @Test
    fun aPackImportedElsewhereIsSaidOnReturn() {
        TestShelves.use(voice = false)
        st.activity
        st.idle()
        assertEquals(st.s(R.string.home_voice_missing), said())
        st.leaveAndReturn { TestShelves.use() }
        assertEquals(st.s(R.string.home_voice_basic), said())
    }

    private companion object {
        const val RETURNS = 3
        const val SETTLE_MS = 50L
    }
}
