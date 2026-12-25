/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main

import android.app.ActivityManager
import android.app.AlertDialog
import android.content.ClipData
import android.content.Intent
import android.os.Looper
import android.os.PersistableBundle
import android.view.MotionEvent
import android.view.View
import android.view.WindowManager
import android.widget.EditText
import androidx.paging.PagingSource
import io.mockk.every
import io.mockk.mockk
import java.time.Duration
import kotlinx.coroutines.job
import kotlinx.coroutines.runBlocking
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.until
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.clipboardManager
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.Robolectric
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.android.controller.ActivityController
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast

/** 复制 in the clipboard entry's editor: a password edited is a password still. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class ClipboardEditCopyTest {

    private val main = shadowOf(Looper.getMainLooper())

    @Before
    fun fresh() = runBlocking {
        settle()
        ClipboardManager.resetDuplicateCheck()
        ClipboardManager.nukeTable()
        Unit
    }

    private suspend fun settle() = ClipboardManager.coroutineContext.job.children.forEach { it.join() }

    private fun recent() = runBlocking {
        settle()
        (ClipboardManager.recentEntries().load(PagingSource.LoadParams.Refresh(null, 50, false)) as PagingSource.LoadResult.Page).data
    }

    private fun copyFromTheEditor(sensitive: Boolean): List<Pair<String, Boolean>> {
        val clip = ClipData.newPlainText(null, "mima1234")
        if (sensitive) clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
        main.idleFor(Duration.ofSeconds(1))
        appContext.clipboardManager.setPrimaryClip(clip)
        val id = recent().single().id
        val page = Robolectric.buildActivity(ClipboardEditActivity::class.java, Intent().putExtra(ClipboardEditActivity.ENTRY_ID, id)).setup()
        until("the entry shown", step = main::idle) { page.get().findViewById<android.widget.EditText>(R.id.clipboard_edit_text).text.toString() == "mima1234" }
        main.idleFor(Duration.ofSeconds(1))
        page.get().findViewById<View>(R.id.clipboard_edit_copy).performClick()
        until("copied", step = main::idle) { appContext.clipboardManager.primaryClip?.description?.label == "" }
        main.idle()
        page.destroy()
        assertEquals(sensitive, appContext.clipboardManager.primaryClip!!.description.extras?.getBoolean(SENSITIVE) ?: false)
        return recent().map { it.text to it.sensitive }
    }

    @Test
    @Uat("TB-401")
    fun aPasswordCopiedFromItsEditorIsStillMarkedOne() = assertEquals(listOf("mima1234" to true), copyFromTheEditor(sensitive = true))

    @Test
    fun otherTextIsNotMarked() = assertEquals(listOf("mima1234" to false), copyFromTheEditor(sensitive = false))

    private companion object {
        const val SENSITIVE = "android.content.extra.IS_SENSITIVE"
    }

    private fun copied(text: String): Int {
        main.idleFor(Duration.ofSeconds(1))
        ClipboardManager.resetDuplicateCheck()
        appContext.clipboardManager.setPrimaryClip(ClipData.newPlainText(null, text))
        return recent().first { it.text == text }.id
    }

    private fun intent(id: Int) = Intent().putExtra(ClipboardEditActivity.ENTRY_ID, id)

    private fun editing(id: Int) = Robolectric.buildActivity(ClipboardEditActivity::class.java, intent(id)).setup()

    private fun ActivityController<ClipboardEditActivity>.text() = get().findViewById<EditText>(R.id.clipboard_edit_text)

    private fun ActivityController<ClipboardEditActivity>.shows(text: String) = until("$text shown", step = main::idle) { text().text.toString() == text }

    // turned, or another app looked at: what was typed is nowhere else
    @Test
    @Uat("TB-453")
    fun whatIsTypedOutlivesATurnAndTheScreenLeft() {
        val page = editing(copied("公园"))
        page.shows("公园")
        page.text().setText("去公园散步")
        page.recreate()
        runBlocking { settle() }
        main.idleFor(Duration.ofSeconds(1))
        assertEquals("去公园散步", page.text().text.toString())
        page.pause().stop().destroy()
        for (typed in listOf(true, false)) {
            val left = editing(recent().single().id)
            left.shows("公园")
            if (typed) left.text().setText("去公园散步")
            left.pause().stop()
            assertEquals("typed: $typed", !typed, left.get().isFinishing)
            left.destroy()
        }
    }

    @Test
    @Uat("TB-453")
    fun leavingOrAnotherEntryAsksBeforeWhatIsTypedGoes() {
        val other = copied("散步")
        val page = editing(copied("公园"))
        page.shows("公园")
        page.text().setText("去公园散步")
        page.newIntent(intent(other))
        main.idle()
        val asked = ShadowDialog.getLatestDialog() as AlertDialog
        assertEquals("去公园散步", page.text().text.toString())
        asked.getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
        main.idle()
        page.get().findViewById<View>(R.id.clipboard_edit_cancel).performClick()
        main.idle()
        assertFalse("asked first", page.get().isFinishing)
        (ShadowDialog.getLatestDialog() as AlertDialog).getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
        main.idle()
        page.newIntent(intent(other))
        main.idle()
        (ShadowDialog.getLatestDialog() as AlertDialog).getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        page.shows("散步")
        page.destroy()
    }

    // the entry past its limit meanwhile: closing as if saved lost the edit
    @Test
    @Uat("TB-453")
    fun anEditOfAnEntryGoneIsSaidAndStaysOpen() {
        val page = editing(copied("公园"))
        page.shows("公园")
        page.text().setText("去公园散步")
        runBlocking { ClipboardManager.nukeTable() }
        page.get().findViewById<View>(R.id.clipboard_edit_ok).performClick()
        until("said", step = main::idle) { ShadowToast.getTextOfLatestToast() == appContext.getString(R.string.clipboard_entry_gone) }
        assertFalse(page.get().isFinishing)
        page.destroy()
    }

    private fun ActivityController<ClipboardEditActivity>.touchBeside() =
        get().onTouchEvent(MotionEvent.obtain(0, 0, MotionEvent.ACTION_UP, -500f, -500f, 0))

    // back once went by onBackPressed, which Android 16 no longer calls
    @Test
    @Uat("TB-453")
    fun backOrATapBesideAsksOnlyWithSomethingTyped() {
        val id = copied("公园")
        val ways = listOf<ActivityController<ClipboardEditActivity>.() -> Unit>({ get().onBackPressedDispatcher.onBackPressed() }, { touchBeside() })
        for (leave in ways) {
            val page = editing(id)
            page.shows("公园")
            page.text().setText("去公园散步")
            page.leave()
            main.idle()
            assertFalse("asked first", page.get().isFinishing)
            (ShadowDialog.getLatestDialog() as AlertDialog).getButton(AlertDialog.BUTTON_NEGATIVE).performClick()
            main.idle()
            assertEquals("去公园散步", page.text().text.toString())
            page.text().setText("公园")
            page.leave()
            assertTrue("nothing typed: closed", page.get().isFinishing)
            page.destroy()
        }
    }

    private val ActivityController<ClipboardEditActivity>.secure get() = get().window.attributes.flags and WindowManager.LayoutParams.FLAG_SECURE != 0

    private fun password(text: String): Int {
        val clip = ClipData.newPlainText(null, text)
        clip.description.extras = PersistableBundle().apply { putBoolean(SENSITIVE, true) }
        main.idleFor(Duration.ofSeconds(1))
        ClipboardManager.resetDuplicateCheck()
        appContext.clipboardManager.setPrimaryClip(clip)
        return recent().first { it.text == text }.id
    }

    // the window left with an edit is in the recent apps: another entry shown in it, a password's say, is not
    @Test
    @Uat("TB-453")
    fun onlyAnEditOfNoPasswordLeftIsInTheRecentApps() {
        val secret = password("mima1234")
        val page = editing(copied("公园"))
        val excluded = mutableListOf<Boolean>()
        val task = mockk<ActivityManager.AppTask>()
        every { task.taskInfo } returns ActivityManager.RecentTaskInfo().apply { taskId = page.get().taskId }
        every { task.setExcludeFromRecents(any()) } answers { excluded += firstArg<Boolean>() }
        shadowOf(appContext.getSystemService(ActivityManager::class.java)).setAppTasks(listOf(task))
        page.shows("公园")
        assertFalse(page.secure)
        page.text().setText("去公园散步")
        page.pause().stop()
        assertEquals(listOf(false), excluded)
        page.start().resume()
        page.newIntent(intent(secret))
        main.idle()
        (ShadowDialog.getLatestDialog() as AlertDialog).getButton(AlertDialog.BUTTON_POSITIVE).performClick()
        page.shows("mima1234")
        assertEquals(listOf(false, true), excluded)
        assertTrue(page.secure)
        page.text().setText("mima12345")
        page.pause().stop()
        assertEquals("a password's edit left", listOf(false, true), excluded)
        page.destroy()
    }

    // past its limit meanwhile, a password was taken for plain text
    @Test
    @Uat("TB-401")
    fun aPasswordGoneAndThePageMadeAgainIsStillOne() {
        val page = editing(password("mima1234"))
        page.shows("mima1234")
        page.text().setText("mima12345")
        runBlocking { ClipboardManager.nukeTable() }
        page.recreate()
        runBlocking { settle() }
        main.idleFor(Duration.ofSeconds(1))
        assertEquals("mima12345", page.text().text.toString())
        assertTrue(page.secure)
        page.get().findViewById<View>(R.id.clipboard_edit_copy).performClick()
        until("copied", step = main::idle) { appContext.clipboardManager.primaryClip?.getItemAt(0)?.text == "mima12345" }
        assertTrue(appContext.clipboardManager.primaryClip!!.description.extras.getBoolean(SENSITIVE))
        page.destroy()
    }

    @Test
    fun turnedBeforeTheEntryIsReadItIsStillShownAndCountsAsUntyped() {
        val page = Robolectric.buildActivity(ClipboardEditActivity::class.java, intent(copied("公园"))).create().start()
        page.recreate()
        page.shows("公园")
        page.get().onBackPressedDispatcher.onBackPressed()
        assertTrue(page.get().isFinishing)
        page.destroy()
    }
}
