/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.InputFeedbacks.InputFeedbackMode
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.input.keyboard.KeyDrawing
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.junit.After
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/**
 * The pages whose rows the shared schema greys out or hides, each with what greys or hides them set: the goldens were
 * drawn by the pages' own conditions before they came from the schema.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h1400dp-port-440dpi")
class SettingConditionsScreenshotTest {

    @get:Rule
    val prefs = PrefsRule()

    private val st = SettingsHarness()

    // the shelf an earlier test of the JVM left (TestShelves' both) would put the voice pack's microphone on the previews' space
    @Before
    fun noPacks() {
        TestShelves.use(text = false, voice = false)
    }

    @After
    fun close() = st.close()

    private val app get() = AppPrefs.getInstance()

    private fun shot(route: SettingsRoute, name: String) {
        st.activity
        st.open(route)
        st.capture("SettingConditionsScreenshotTest/$name")
    }

    @Test
    fun soundAndVibrationOff() {
        prefs.set(app.keyboard.hapticOnKeyPress, InputFeedbackMode.Disabled)
        prefs.set(app.keyboard.soundOnKeyPress, InputFeedbackMode.Disabled)
        shot(SettingsRoute.SoundAndVibration, "sound-vibration-off")
    }

    @Test
    fun soundAndVibrationOn() {
        prefs.set(app.keyboard.hapticOnKeyPress, InputFeedbackMode.Enabled)
        prefs.set(app.keyboard.soundOnKeyPress, InputFeedbackMode.Enabled)
        shot(SettingsRoute.SoundAndVibration, "sound-vibration-on")
    }

    @Test
    fun clipboardHistoryOff() {
        prefs.set(app.clipboard.clipboardListening, false)
        shot(SettingsRoute.Clipboard, "clipboard-off")
    }

    @Test
    fun themeNotFollowingTheSystem() {
        // the theme a keyboard test of the JVM left set (KeyboardHarness' theme) would be the one in use
        prefs.set(ThemeManager.prefs.normalModeTheme, ThemeManager.DefaultTheme)
        prefs.set(ThemeManager.prefs.followSystemDayNightTheme, false)
        shot(SettingsRoute.Theme, "theme-not-following")
    }

    // the fake host has no options until given: without them the page says it has none and draws no rows
    private fun sharedInput(name: String) {
        runBlocking { st.api.setImOptions(InputMethodCatalog.PINYIN, EngineOptions().page(InputMethodCatalog.PINYIN)!!.leaves()) }
        shot(SettingsRoute.SharedInput, name)
    }

    @Test
    fun sharedInputWithStrokesDrawn() {
        prefs.set(app.keyboard.keyDrawing, KeyDrawing.StrokeFilter)
        sharedInput("shared-strokes")
    }

    @Test
    fun sharedInputGliding() {
        prefs.set(app.keyboard.keyDrawing, KeyDrawing.Glide)
        sharedInput("shared-glide")
    }
}
