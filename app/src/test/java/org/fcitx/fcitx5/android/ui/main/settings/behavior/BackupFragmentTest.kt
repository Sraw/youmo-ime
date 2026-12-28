/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings.behavior

import android.net.Uri
import android.os.Looper
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import io.mockk.every
import io.mockk.mockkObject
import io.mockk.unmockkObject
import java.io.File
import java.time.Duration
import java.util.concurrent.CountDownLatch
import javax.xml.parsers.DocumentBuilderFactory
import kotlinx.coroutines.CompletableDeferred
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.ExperimentalCoroutinesApi
import kotlinx.coroutines.awaitCancellation
import kotlinx.coroutines.delay
import kotlinx.coroutines.launch
import kotlinx.coroutines.test.StandardTestDispatcher
import kotlinx.coroutines.test.advanceTimeBy
import kotlinx.coroutines.test.resetMain
import kotlinx.coroutines.test.runCurrent
import kotlinx.coroutines.test.runTest
import kotlinx.coroutines.test.setMain
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.user.ImportedText
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.until
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast
import org.w3c.dom.Element
import timber.log.Timber

@OptIn(ExperimentalCoroutinesApi::class)
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class BackupFragmentTest {

    // a reopen that still throws (SQLiteFullException, a stub off the device)
    @Test
    fun fcitxStartsAgainThoughTheClipboardCannotReopen() = runTest {
        val done = mutableListOf<String>()
        restartAfterFailedImport({
            done += "clipboard"
            throw IllegalStateException("database or disk is full")
        }) { done += "fcitx" }
        assertEquals(listOf("clipboard", "fcitx"), done)
    }

    @Test
    fun anErrorReopeningTheClipboardGoesOnAfterFcitxStarts() = runTest {
        val done = mutableListOf<String>()
        val thrown = runCatching { restartAfterFailedImport({ throw AssertionError("a bug") }) { done += "fcitx" } }.exceptionOrNull()
        // rethrown, not made a log line
        assertTrue(thrown.toString(), thrown is Error)
        // no one may await the Error: the keyboard is not left without fcitx for it
        assertEquals(listOf("fcitx"), done)
    }

    @Test
    fun aCancellationWhileTheClipboardReopensGoesOnUnloggedAfterFcitxStarts() = runTest {
        val done = mutableListOf<String>()
        val logged = mutableListOf<String>()
        val tree = object : Timber.Tree() {
            override fun log(priority: Int, tag: String?, message: String, t: Throwable?) {
                // the process's one tree: another test's thread may still write
                if ("reopen the clipboard" in message) logged += message
            }
        }
        Timber.plant(tree)
        try {
            val job = launch {
                restartAfterFailedImport({ awaitCancellation() }) { done += "fcitx" }
                done += "after"
            }
            runCurrent()
            job.cancel()
            job.join()
        } finally {
            Timber.uproot(tree)
        }
        assertEquals(listOf("fcitx"), done)
        assertEquals(emptyList<String>(), logged)
    }

    // the page left, or the phone turned, while fcitx is stopped
    @OptIn(ExperimentalCoroutinesApi::class)
    @Test
    fun fcitxStartsAgainThoughThePageIsGone() = runTest {
        Dispatchers.setMain(StandardTestDispatcher(testScheduler))
        try {
            val done = mutableListOf<String>()
            val page = launch {
                outliving(backgroundScope, { done += "fcitx" }) {
                    done += "stopped"
                    delay(100)
                    throw IllegalStateException("not recovered")
                }
            }
            runCurrent()
            page.cancel()
            advanceTimeBy(200)
            assertEquals(listOf("stopped", "fcitx"), done)
        } finally {
            Dispatchers.resetMain()
        }
    }

    // the one way on from a restore not done: the page's row, by the name it then has
    @Test
    fun aRestoreNotDoneSaysWhichRowTriesAgain() {
        for (values in listOf("values", "values-zh-rCN", "values-zh-rTW")) {
            val strings = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(File("src/main/res/$values/strings.xml")).getElementsByTagName("string")
            val texts = (0 until strings.length).map { strings.item(it) as Element }.associate { it.getAttribute("name") to it.textContent }
            val row = texts.getValue("restore_again")
            for (busy in listOf("restore_busy", "restore_busy_unavailable", "restore_busy_no_room", "restore_abandon_busy", "restore_abandon_busy_no_room")) {
                assertTrue("$values: $busy", row in texts.getValue(busy))
            }
        }
    }

    // the restart after a restore ended the import half done, unsaid
    @Test
    @Uat("PR-144")
    fun aBackupPickedWhileAPackIsImportedWaits() {
        val held = CountDownLatch(1)
        val importer = PackImports.importer
        PackImports.importer = { _, _, _, _ -> held.await(); ImportResult.Refused(Refusal.NotAPack("")) }
        SettingsHarness().use { st ->
            try {
                st.open(SettingsRoute.Backup())
                assertTrue(PackImports.start(st.activity, listOf(Uri.parse("file:///sdcard/a.youmopack"))))
                (st.page as BackupFragment).picked(Uri.parse("content://files/x.youmobackup"))
                assertEquals(st.s(R.string.pack_import_busy), ShadowToast.getTextOfLatestToast())
                assertNull(ShadowDialog.getLatestDialog())
            } finally {
                held.countDown()
                until("import over", step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(10)) }) { PackImports.running.value == null }
                PackImports.importer = importer
                PackImports.reset()
            }
        }
    }

    // the restart ends whichever was begun meanwhile
    @Test
    @Uat("PR-144")
    fun nothingIsImportedOrRestoredWhileARestoreRuns() {
        SettingsHarness().use { st ->
            try {
                st.open(SettingsRoute.Backup())
                val held = CompletableDeferred<Unit>()
                val restore = FcitxApplication.getInstance().coroutineScope.launch(Dispatchers.Main) { outliving(reopen = {}) { held.await() } }
                st.idle()
                (st.page as BackupFragment).picked(Uri.parse("content://files/x.youmobackup"))
                assertEquals(st.s(R.string.backup_restoring), ShadowToast.getTextOfLatestToast())
                assertFalse(PackImports.start(st.activity, listOf(Uri.parse("file:///sdcard/a.youmopack"))))
                held.complete(Unit)
                until("restore over", step = st::idle) { restore.isCompleted }
                assertNull(PackImports.busy())
            } finally {
                PackImports.reset()
            }
        }
    }

    // 学习备份's file: merged, as from its own page, not refused as no backup
    @Test
    @Uat("PR-144")
    fun aLearningBackupPickedAsksToBeMerged() {
        val file = "FXLB".toByteArray() + byteArrayOf(0, 0, 0, 1)
        val uri = Uri.parse("content://files/youmo-words.fxlb")
        val api = FakeHostApi()
        api.learned = { BackupResult() }
        SettingsHarness(api).use { st ->
            shadowOf(st.activity.contentResolver).registerInputStreamSupplier(uri) { file.inputStream() }
            st.open(SettingsRoute.Backup())
            (st.page as BackupFragment).picked(uri)
            fun yes() = (ShadowDialog.getLatestDialog() as? AlertDialog)?.takeIf { it.isShowing }?.getButton(AlertDialog.BUTTON_POSITIVE)
            until("asked", step = st::idle) { yes()?.isShown == true }
            val source = st.s(R.string.learning_backup_earlier_version)
            assertEquals(
                st.activity.getString(R.string.learning_restore_confirm_undated, source),
                ShadowDialog.getLatestDialog().findViewById<TextView>(android.R.id.message).text.toString(),
            )
            yes()!!.performClick()
            until("merged", step = st::idle) { api.calls.any { "Restore" in it } }
        }
    }

    @Test
    @Uat("PR-144")
    fun aLearningBackupPickedWithTheEngineNotLoadedSaysSo() {
        val uri = Uri.parse("content://files/youmo-words.fxlb")
        mockkObject(ImportedText)
        try {
            every { ImportedText.isLearningBackup(any()) } throws UnsatisfiedLinkError("no libyoumo_engine_ffi.so")
            SettingsHarness().use { st ->
                shadowOf(st.activity.contentResolver).registerInputStreamSupplier(uri) { "FXLB".byteInputStream() }
                st.open(SettingsRoute.Backup())
                (st.page as BackupFragment).picked(uri)
                until("said", step = st::idle) {
                    ShadowDialog.getLatestDialog()?.findViewById<TextView>(android.R.id.message)?.text?.toString() == st.s(R.string.engine_unavailable_here)
                }
            }
        } finally {
            unmockkObject(ImportedText)
        }
    }
}
