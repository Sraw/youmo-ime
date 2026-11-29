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
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.PackShelf
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.nio.file.Files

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
        VoiceFeature.funLoadsForTest = null
        VoiceFeature.lastFunLoads = null
        TestShelves.use()
    }

    private fun said() = st.pref(R.string.voice_settings).summary?.toString()

    private fun enhanced(): PackShelf {
        val dir = Files.createTempDirectory("packs").toFile()
        val requirements = TestShelves.requirements + (PackKind.VOICE to PackRequirement(1..1, mapOf(PackKind.VOICE.engine to 1, EngineSupport.FUN to 1)))
        val shelf = PackShelf(dir, listOf(TestShelves.packs.publicKey), requirements).apply { load() }
        val files = mapOf("voice/test.txt" to "fun".toByteArray())
        val manifest = TestShelves.packs.manifest(PackKind.VOICE, files, engine = EngineSupport.FUN)
        check(shelf.import(TestShelves.pack(PackKind.TEXT).inputStream()) is ImportResult.Imported)
        check(shelf.import(TestShelves.packs.pack(PackKind.VOICE, files, manifest = manifest).inputStream()) is ImportResult.Imported)
        return shelf
    }

    @Test
    fun theRowSaysWhichVoiceOrWhyNone() {
        st.activity
        st.idle()
        assertEquals(st.s(R.string.home_voice_basic), said())
        // the pack gone while the page is open
        TestShelves.use(voice = false)
        until("no pack said", { said() }, step = st::idle) { said() == st.s(R.string.home_voice_missing) }
        VoiceFeature.funLoadsForTest = { true }
        PackStore.useShelf(enhanced())
        until("enhanced said", { said() }, step = st::idle) { said() == st.s(R.string.home_voice_enhanced) }
    }

    // its runtime not loading is known only after a read: said once read
    @Test
    fun anEnhancedPackWhoseRuntimeDoesNotLoadIsSaidSo() {
        VoiceFeature.funLoadsForTest = { false }
        PackStore.useShelf(enhanced())
        st.activity
        until("unloadable said", { said() }, step = st::idle) { said() == st.s(R.string.home_voice_fun_unloadable) }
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
}
