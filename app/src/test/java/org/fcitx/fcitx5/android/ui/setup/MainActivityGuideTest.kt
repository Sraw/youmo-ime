/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import android.app.Application
import android.content.Intent
import android.net.Uri
import android.os.Looper
import kotlinx.coroutines.CompletableDeferred
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.engine.rs.ffi.InternalException
import org.fcitx.fcitx5.android.guide.GuidePolicy
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.MainFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import java.time.Duration

/** What MainActivity opens over the launcher, the keyboard's pages and a picker, the engine read or not yet. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class MainActivityGuideTest : SetupActivityFixture() {

    /** From the keyboard's 需要导入文字包, left at once: the launcher's next resume this process opens nothing. */
    @Test
    @Uat("GD-10")
    fun thePackGateLeftByBackDoesNotComeBack() {
        SetupActivity.skipped = true
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.Packs).putExtra(MainActivity.EXTRA_PACK_GATE, true)
        SettingsHarness(api, intent).use { st ->
            val opened = shadowOf(st.activity).nextStartedActivity
            assertEquals(SetupActivity::class.java.name, opened.component?.className)
            val a = launch(opened).get()
            assertEquals(GuidePolicy.PACK, a.at())
            while (!a.isFinishing) {
                a.onBackPressedDispatcher.onBackPressed()
                settle(a)
            }
            st.leaveAndReturn()
            assertNull(shadowOf(st.activity).nextStartedActivity)
        }
    }

    @Test
    @Uat("GD-11")
    fun aKeyboardsPageOpensNothingAndTheLauncherAfterDoes() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            st.activity
            assertNull(shadowOf(st.activity).nextStartedActivity)
            // a file picker the page opened, back from it: still the page, not the guide over it
            st.activity.startActivity(Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*"))
            assertEquals(Intent.ACTION_OPEN_DOCUMENT, shadowOf(st.activity).nextStartedActivity?.action)
            st.leaveAndReturn()
            assertNull(shadowOf(st.activity).nextStartedActivity)
            // a permission's dialog: paused, not stopped
            st.dialogOver()
            assertNull(shadowOf(st.activity).nextStartedActivity)
            st.leaveAndReturn()
            assertEquals(SetupActivity::class.java.name, shadowOf(st.activity).nextStartedActivity?.component?.className)
        }
    }

    @Test
    fun aDialogBeforeAPickerPutsNothingOverThePage() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            assertNull(shadowOf(st.activity).nextStartedActivity)
            st.dialogOver()
            st.activity.startActivity(Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*"))
            assertEquals(Intent.ACTION_OPEN_DOCUMENT, shadowOf(st.activity).nextStartedActivity?.action)
            st.leaveAndReturn()
            assertNull(shadowOf(st.activity).nextStartedActivity)
        }
    }

    @Test
    fun aPageThatCouldNotOpenIsNoPageOpened() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            assertNull(shadowOf(st.activity).nextStartedActivity)
            shadowOf(st.activity.application).checkActivities(true)
            runCatching { st.activity.startActivity(Intent("org.fcitx.fcitx5.android.test.NOWHERE")) }
            shadowOf(st.activity.application).checkActivities(false)
            st.leaveAndReturn()
            assertEquals(SetupActivity::class.java.name, shadowOf(st.activity).nextStartedActivity?.component?.className)
        }
    }

    @Test
    fun aRotationPutsNothingOverThePageInUse() {
        val intent = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_RUN)
            .putExtra(MainActivity.EXTRA_SETTINGS_ROUTE, SettingsRoute.InputMethodList)
        SettingsHarness(api, intent).use { st ->
            assertNull(shadowOf(st.activity).nextStartedActivity)
            st.recreate()
            assertNull(shadowOf(st.activity).nextStartedActivity)
        }
    }

    /** An upgrade's intros, the engine answering late: opened over the home page only, decided for what is on screen then. */
    @Test
    @Uat("GD-13")
    fun anEngineAnsweringLateOpensTheIntrosOverTheHomePageOnly() = assertRows(
        "answered after the 10 s wait: still opened" to {
            slowly { st, gate ->
                shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(SLOW_S))
                assertNull(st.started())
                gate.complete(Unit)
                st.idle()
                assertEquals(SetupActivity::class.java.name, st.started())
            }
        },
        "a rotation meanwhile asks again" to {
            slowly { st, gate ->
                st.recreate()
                gate.complete(Unit)
                st.idle()
                assertEquals(SetupActivity::class.java.name, st.started())
            }
        },
        "a page opened meanwhile: nothing over it nor marked seen, the launcher's next resume opens them" to {
            slowly { st, gate ->
                st.open(SettingsRoute.InputMethodList)
                gate.complete(Unit)
                st.idle()
                assertNull(st.started())
                st.recreate()
                assertNull(st.started())
                assertEquals("", internal.introSeen.getValue())
                st.leaveAndReturn()
                assertEquals(SetupActivity::class.java.name, st.started())
            }
        },
        "a picker opened meanwhile, Android saying no leave for it: nothing over it nor marked seen" to {
            slowly { st, gate ->
                st.activity.startActivity(Intent(Intent.ACTION_OPEN_DOCUMENT).setType("*/*"))
                gate.complete(Unit)
                st.idle()
                assertEquals(Intent.ACTION_OPEN_DOCUMENT, shadowOf(st.activity).nextStartedActivity?.action)
                assertNull(st.started())
                assertEquals("", internal.introSeen.getValue())
            }
        },
    )

    // each row from an upgrade's prefs, with a harness and an engine of its own
    private fun slowly(row: (SettingsHarness, CompletableDeferred<Unit>) -> Unit) {
        // a row that failed before taking its start must not hand it to the next
        val app = shadowOf(context as Application)
        while (app.nextStartedActivity != null) Unit
        SetupActivity.skipped = false
        upgraded()
        val gate = CompletableDeferred<Unit>()
        SettingsHarness(api, host = slowHost(gate)).use { st ->
            st.activity
            row(st, gate)
        }
    }

    /** The engine's library missing: no guide, the settings' home (which says the engine failed), nothing after a return. */
    @Test
    fun withoutTheEngineTheHomeOpensInsteadOfTheGuide() {
        val made = MainActivity.Hooks.opening
        MainActivity.Hooks.opening = { _, _ -> throw UnsatisfiedLinkError("no libyoumo_engine_ffi.so") }
        try {
            SettingsHarness(api).use { st ->
                assertNull(st.started())
                assertTrue(st.page.toString(), st.page is MainFragment)
                st.leaveAndReturn()
                st.recreate()
                assertNull(st.started())
            }
        } finally {
            MainActivity.Hooks.opening = made
        }
    }

    /** A panic in the opening (uniffi's InternalException) as the library missing: the settings' home, no guide. */
    @Test
    fun aPanicInTheOpeningOpensTheHome() {
        val made = MainActivity.Hooks.opening
        MainActivity.Hooks.opening = { _, _ -> throw InternalException("panicked") }
        try {
            SettingsHarness(api).use { st ->
                assertNull(st.started())
                assertTrue(st.page.toString(), st.page is MainFragment)
                st.recreate()
                assertNull(st.started())
            }
        } finally {
            MainActivity.Hooks.opening = made
        }
    }

    /** A file the app does not open asks nothing: an opening as the launcher's, which the guide follows. */
    @Test
    @Uat("GD-11")
    fun aFileNotOpenedIsTheLaunchersOpening() {
        fun view(uri: String) = Intent(context, MainActivity::class.java).setAction(Intent.ACTION_VIEW).setData(Uri.parse(uri))
        SettingsHarness(api, view("http://example.com/words.txt")).use { st ->
            assertEquals(SetupActivity::class.java.name, st.started())
        }
        // a dictionary to import: its question alone
        SettingsHarness(api, view("content://downloads/1")).use { st ->
            assertNull(st.started())
        }
    }
}
