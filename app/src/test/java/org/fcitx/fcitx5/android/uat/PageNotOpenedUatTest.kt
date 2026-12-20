/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.app.KeyguardManager
import android.content.ActivityNotFoundException
import android.content.Intent
import android.os.PowerManager
import android.view.View
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.PackGateView
import org.fcitx.fcitx5.android.input.PageOpening
import org.fcitx.fcitx5.android.ui.main.ClipboardEditActivity
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.utils.AppUtil
import org.fcitx.fcitx5.android.utils.KeyboardPages
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowBuild

/** Pages opened from the keyboard. Robolectric starts no activity by itself: not built here, the system refused it. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class PageNotOpenedUatTest {

    private val h = KeyboardHarness()

    @Before
    fun start() {
        h.start()
    }

    @After
    fun close() {
        h.close()
        TestShelves.use()
    }

    private val app get() = RuntimeEnvironment.getApplication()

    private fun s(id: Int) = h.service.getString(id)

    private fun panel(entry: Int) {
        h.tap(h.described(s(R.string.expand_toolbar)))
        h.after(500)
        h.tap(h.described(s(R.string.status_area)))
        val title = KeyboardHarness.all(h.inputView).first { h.shown(it) && it is TextView && it.text.toString() == s(entry) }
        h.tap(generateSequence(title) { it.parent as? View }.first { it.hasOnClickListeners() })
    }

    private fun opened(): Intent? = shadowOf(app).nextStartedActivity

    private fun pastTheWait(own: Boolean = true) =
        h.advance((if (own) PageOpening.OWN_MS else PageOpening.OTHER_MS) + 100)

    private fun said() = h.noticeTexts().filter { it.isNotEmpty() }

    private fun refused(entry: Int) {
        panel(entry)
        assertEquals(MainActivity::class.java.name, opened()?.component?.className)
        assertNull("not before the page had its time", h.notice())
        pastTheWait()
        assertEquals(listOf(s(R.string.page_not_opened)), said())
    }

    @Test
    @Uat("LC-52")
    fun theThemePageRefusedIsSaid() = refused(R.string.theme)

    @Test
    @Uat("LC-52")
    fun theInputMethodsSettingsRefusedAreSaid() = refused(R.string.input_method_options)

    @Test
    @Uat("LC-52")
    fun theKeysPageRefusedIsSaidAndAgainTheNextTime() {
        refused(R.string.virtual_keyboard)
        h.after(7000)
        assertNull("gone by itself", h.notice())
        AppUtil.launchMainToKeyboard(h.service)
        pastTheWait()
        assertEquals(listOf(s(R.string.page_not_opened)), said())
    }

    @Test
    @Uat("LC-52")
    fun aPageThatComesUpIsSaidNothingOver() {
        panel(R.string.theme)
        Robolectric.buildActivity(ClipboardEditActivity::class.java).create()
        pastTheWait()
        assertNull(h.notice())
    }

    // already in front, the page is only paused and resumed for the new intent
    @Test
    @Uat("LC-52")
    fun aPageAlreadyOpenIsSaidNothingOver() {
        val page = Robolectric.buildActivity(ClipboardEditActivity::class.java).setup()
        panel(R.string.theme)
        page.pause().newIntent(Intent()).resume()
        pastTheWait()
        assertNull(h.notice())
        // stopped behind, then asked for and never brought forward
        page.pause().stop()
        AppUtil.launchMainToThemeList(h.service)
        pastTheWait()
        assertEquals(listOf(s(R.string.page_not_opened)), said())
    }

    @Test
    @Uat("LC-52")
    fun anErrorIsSaidAtOnceAndOnce() {
        KeyboardPages.open { throw ActivityNotFoundException() }
        h.idle()
        assertEquals(listOf(s(R.string.page_not_opened)), said())
        h.after(7000)
        assertNull(h.notice())
    }

    @Test
    @Uat("LC-52")
    fun anotherAppsPageIsToldByTheKeyboardGoing() {
        KeyboardPages.open(own = false) {}
        pastTheWait()
        assertNull("its process may have to start", h.notice())
        h.service.onWindowHidden()
        h.service.onWindowShown()
        pastTheWait(own = false)
        assertNull(h.notice())
        KeyboardPages.open(own = false) {}
        pastTheWait(own = false)
        assertEquals(listOf(s(R.string.page_not_opened)), said())
    }

    @Test
    @Uat("LC-52")
    fun withTheScreenOffNothingIsSaidAndLockedSaysWhen() {
        val power = shadowOf(app.getSystemService(PowerManager::class.java))
        power.turnScreenOn(false)
        AppUtil.launchMain(h.service)
        pastTheWait()
        assertNull(h.notice())
        power.turnScreenOn(true)
        shadowOf(app.getSystemService(KeyguardManager::class.java)).setKeyguardLocked(true)
        AppUtil.launchMain(h.service)
        pastTheWait()
        assertEquals(listOf(s(R.string.page_not_opened_locked)), said())
    }

    @Test
    @Uat("LC-52")
    fun xiaomisPermissionIsNamed() {
        ShadowBuild.setManufacturer("Xiaomi")
        AppUtil.launchMain(h.service)
        pastTheWait()
        assertEquals(listOf(s(R.string.page_not_opened_pop_up)), said())
    }

    @Test
    @Uat("LC-52")
    fun overTheImportPromptItIsSaidToo() {
        TestShelves.use(text = false, voice = true)
        h.idle()
        val gate = KeyboardHarness.all(h.inputView).first { it is PackGateView }
        h.tap(gate)
        pastTheWait()
        assertEquals(listOf(s(R.string.page_not_opened)), said())
    }
}
