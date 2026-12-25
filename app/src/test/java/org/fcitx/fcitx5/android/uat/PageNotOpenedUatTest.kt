/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.app.AlertDialog
import android.app.KeyguardManager
import android.content.ActivityNotFoundException
import android.content.DialogInterface
import android.content.Intent
import android.os.PowerManager
import android.os.TransactionTooLargeException
import android.os.UserManager
import android.view.View
import android.widget.TextView
import androidx.lifecycle.lifecycleScope
import kotlinx.coroutines.launch
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.PackGateView
import org.fcitx.fcitx5.android.input.PageOpening
import org.fcitx.fcitx5.android.input.dialog.InputMethodPickerDialog
import org.fcitx.fcitx5.android.ui.main.ClipboardEditActivity
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.utils.AppUtil
import org.fcitx.fcitx5.android.utils.KeyboardPages
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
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
import org.robolectric.shadows.ShadowDialog

/** Pages opened from the keyboard. Robolectric starts no activity by itself: not built here, the system refused it. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class PageNotOpenedUatTest {

    private var h = KeyboardHarness()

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

    private fun pastTheWait() = h.advance(PageOpening.COMES_UP_MS + 100)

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
        refused(R.string.toolbar_key_settings)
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
    fun theKeyboardPutAwayEndsTheWait() {
        AppUtil.launchMain(h.service)
        h.service.onWindowHidden()
        h.service.onWindowShown()
        pastTheWait()
        assertNull(h.notice())
    }

    // each of the app's pages the keyboard opens, by the call its button makes
    @Test
    @Uat("LC-52")
    fun everyPageOfTheAppsIsWaitedFor() {
        val pages = mapOf<String, () -> Unit>(
            "home" to { AppUtil.launchMain(h.service) },
            "packs" to { AppUtil.launchMainToPacks(h.service) },
            "keys" to { AppUtil.launchMainToKeyboard(h.service) },
            "toolbar" to { AppUtil.launchMainToToolbar(h.service) },
            "input methods" to { AppUtil.launchMainToInputMethodList(h.service) },
            "scroll list" to { AppUtil.launchMainToScrollList(h.service, "nine") },
            "themes" to { AppUtil.launchMainToThemeList(h.service) },
            "input method" to { AppUtil.launchMainToInputMethodConfig(h.service, "pinyin", "拼音") },
            "phrase" to { AppUtil.launchQuickPhraseEditor(h.service, content = "你好") },
            "clip" to { AppUtil.launchClipboardEdit(h.service, 1) },
        )
        for ((page, open) in pages) {
            open()
            assertNotNull(page, opened())
            assertNull("$page: not before its time", h.notice())
            pastTheWait()
            assertEquals(page, listOf(s(R.string.page_not_opened)), said())
            h.after(7000)
            assertNull("$page: gone by itself", h.notice())
        }
    }

    @Test
    @Uat("LC-52")
    fun lockedNoPageIsOpenedAndItSaysWhen() {
        // a keyboard of its own each, made unlocked, no page left over: a row that fails leaves nothing for the next
        fun locked(keyguard: Boolean, unlocked: Boolean) {
            h.close()
            shadowOf(app.getSystemService(KeyguardManager::class.java)).setKeyguardLocked(false)
            shadowOf(app.getSystemService(UserManager::class.java)).setUserUnlocked(true)
            h = KeyboardHarness()
            h.start()
            generateSequence { opened() }.count()
            shadowOf(app.getSystemService(KeyguardManager::class.java)).setKeyguardLocked(keyguard)
            shadowOf(app.getSystemService(UserManager::class.java)).setUserUnlocked(unlocked)
            AppUtil.launchMainToThemeList(h.service)
            h.idle()
            assertNull("nothing comes up behind the lock", opened())
            assertEquals(listOf(s(R.string.page_not_opened_locked)), said())
            h.after(7000)
            assertNull("gone by itself", h.notice())
        }
        assertRows(
            "on the lock screen" to { locked(keyguard = true, unlocked = true) },
            "the lock screen gone, the storage not unlocked yet" to { locked(keyguard = false, unlocked = false) },
        )
    }

    private fun clipMenu(item: Int) {
        h.copied("公园")
        h.clipboard("公园")
        h.entry("公园")!!.performLongClick()
        h.idle()
        h.menuPick(s(item))
        h.idle()
    }

    // its sheet may leave the keyboard up, so not coming is not told
    @Test
    @Uat("LC-52")
    fun theShareSheetIsNotWaitedFor() {
        clipMenu(R.string.share)
        assertEquals(Intent.ACTION_CHOOSER, opened()?.action)
        h.advance(10_000)
        assertNull(h.notice())
    }

    @Test
    @Uat("LC-52")
    fun lockedTheShareSheetIsNotOpenedEither() {
        shadowOf(app.getSystemService(KeyguardManager::class.java)).setKeyguardLocked(true)
        clipMenu(R.string.share)
        assertNull(opened())
        assertEquals(listOf(s(R.string.page_not_opened_locked)), said())
    }

    private fun picked(button: Int) {
        h.service.lifecycleScope.launch {
            h.service.showDialog(InputMethodPickerDialog.build(h.api, h.service, h.inputView.context))
        }
        h.idle()
        (ShadowDialog.getLatestDialog() as AlertDialog).getButton(button).performClick()
        h.idle()
    }

    // the first one's going, told after the second is up, took the second for gone: it stayed over the app
    @Test
    fun theDialogShownOverAnotherGoesWithTheKeyboard() {
        h.service.lifecycleScope.launch {
            repeat(2) { h.service.showDialog(InputMethodPickerDialog.build(h.api, h.service, h.inputView.context)) }
        }
        h.idle()
        val second = ShadowDialog.getLatestDialog()
        assertTrue(second.isShowing)
        h.service.onFinishInputView(true)
        h.idle()
        assertFalse(second.isShowing)
    }

    @Test
    @Uat("LC-52")
    fun thePickersInputMethodsPageIsWaitedFor() {
        picked(DialogInterface.BUTTON_NEUTRAL)
        assertNotNull(opened())
        pastTheWait()
        assertEquals(listOf(s(R.string.page_not_opened)), said())
    }

    // a phone without the system's page
    @Test
    @Uat("LC-52")
    fun thePickersMissingSystemPageIsSaidInItsOwnWordsOnce() {
        shadowOf(app).checkActivities(true)
        picked(DialogInterface.BUTTON_POSITIVE)
        assertEquals(listOf(s(R.string.system_input_method_settings_missing)), said())
        h.advance(10_000)
        assertNull(h.notice())
    }

    @Test
    @Uat("LC-52")
    fun anErrorIsSaidAtOnceInItsOwnWords() {
        val errors = mapOf(
            SecurityException() to R.string.page_not_opened,
            ActivityNotFoundException() to R.string.page_missing,
            RuntimeException("Failure from system", TransactionTooLargeException()) to R.string.page_text_too_long,
            IllegalStateException() to R.string.page_failed,
        )
        for ((error, words) in errors) {
            KeyboardPages.open { throw error }
            h.idle()
            assertEquals("$error", listOf(s(words)), said())
            h.after(7000)
            assertNull("$error: once", h.notice())
        }
    }

    @Test
    @Uat("LC-52")
    fun withTheScreenOffNothingIsSaid() {
        AppUtil.launchMain(h.service)
        shadowOf(app.getSystemService(PowerManager::class.java)).turnScreenOn(false)
        pastTheWait()
        assertNull(h.notice())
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
