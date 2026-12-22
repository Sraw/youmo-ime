/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.app.LocaleManager
import android.content.Context
import android.content.res.Configuration
import android.content.res.Resources
import android.os.Build
import android.os.LocaleList
import android.os.SystemClock
import androidx.appcompat.app.AppCompatDelegate
import androidx.core.os.LocaleListCompat
import androidx.navigation.fragment.NavHostFragment
import androidx.preference.Preference
import androidx.test.core.app.ActivityScenario
import androidx.test.platform.app.InstrumentationRegistry
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.input.voice.VoiceFeature
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.setup.SetupActivity
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNotEquals
import org.junit.Before
import org.junit.Test
import java.util.Locale

/**
 * 语音输入's 语音包 row in the app's own language, not the phone's. Below Android 13 AppCompat puts the app's language on
 * an activity's resources alone, the application's keep the phone's: Robolectric gives both one Resources, so only a
 * device tells a line read through the application's context from one read through the page's.
 */
class VoiceSettingsLanguageDeviceTest {

    private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
    private val app: Context get() = instrumentation.targetContext.applicationContext

    @Before
    fun noGuide() {
        // the guide or an intro over the page would stop it, and a stopped page reads no pack
        SetupActivity.skipped = true
        VoiceSettingsFragment.lastEngineLine = null
        // from 13, an install's first activity has appcompat hand the system the language it kept before 13, none here,
        // over whatever is chosen: that one is had before the test chooses
        ActivityScenario.launch(MainActivity::class.java).close()
    }

    @After
    fun phonesLanguage() {
        VoiceSettingsFragment.lastEngineLine = null
        SetupActivity.skipped = false
        appLocales(LocaleList.getEmptyLocaleList())
    }

    @Test
    fun thePackRowIsInTheAppsLanguage() {
        // the other of English and Chinese than the phone's
        val phone = app.resources.configuration.locales[0]
        val other = if (phone.language == "en") Locale.SIMPLIFIED_CHINESE else Locale.ENGLISH
        val inOther = app.createConfigurationContext(Configuration(app.resources.configuration).apply { setLocales(LocaleList(other)) })
        val status = PackStore.status(PackKind.VOICE)
        val expected = VoiceFeature.engineLine(inOther, status)
        assertNotEquals("the line differs in the two languages", VoiceFeature.engineLine(app, status), expected)

        appLocales(LocaleList(other))
        ActivityScenario.launch(MainActivity::class.java).use { scenario ->
            scenario.onActivity { activity ->
                assertEquals("the page in the app's language", inOther.getString(R.string.voice_engine), activity.getString(R.string.voice_engine))
                nav(activity).navController.navigate(SettingsRoute.Voice)
            }
            var said: String? = null
            val until = SystemClock.uptimeMillis() + WAIT_MS
            while (SystemClock.uptimeMillis() < until) {
                scenario.onActivity { said = packRow(it)?.summary?.toString() }
                if (said == expected) break
                SystemClock.sleep(STEP_MS)
            }
            assertEquals("the pack's line in the app's language", expected, said)
        }
    }

    /**
     * From 13 appcompat hands this to the system through a live activity's context and drops it when none is up, as here.
     * The system then sends the process its new configuration later: an activity launched before it lands is in the old
     * language, and one put back late lands on the next test.
     */
    private fun appLocales(locales: LocaleList) {
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.TIRAMISU) {
            app.getSystemService(LocaleManager::class.java).applicationLocales = locales
            val want = (if (locales.isEmpty) Resources.getSystem().configuration.locales else locales)[0]
            val until = SystemClock.uptimeMillis() + WAIT_MS
            // by language and region: the system may hand back a script too (zh_Hans_CN for zh-CN)
            while (app.resources.configuration.locales[0].let { it.language != want.language || it.country != want.country }) {
                check(SystemClock.uptimeMillis() < until) { "the process still in ${app.resources.configuration.locales}, not $want" }
                SystemClock.sleep(STEP_MS)
            }
        } else {
            instrumentation.runOnMainSync { AppCompatDelegate.setApplicationLocales(LocaleListCompat.wrap(locales)) }
        }
    }

    private fun nav(activity: MainActivity) = activity.supportFragmentManager.findFragmentById(R.id.nav_host_fragment) as NavHostFragment

    private fun packRow(activity: MainActivity): Preference? =
        (nav(activity).childFragmentManager.primaryNavigationFragment as? VoiceSettingsFragment)?.findPreference(VoiceSettingsFragment.ENGINE_KEY)

    private companion object {
        const val WAIT_MS = 10_000L
        const val STEP_MS = 100L
    }
}
