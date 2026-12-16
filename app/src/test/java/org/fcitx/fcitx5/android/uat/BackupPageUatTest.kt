/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.uat

import android.net.Uri
import android.widget.TextView
import androidx.lifecycle.Lifecycle
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.backupZip
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.behavior.BackupFragment
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayOutputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream
import java.util.zip.ZipInputStream

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class BackupPageUatTest : SettingsPageUat() {

    /** What the page says of a file picked to restore from, [BackupFragment]'s loading dialog past. */
    private fun said(name: String, file: () -> InputStream): String {
        val uri = Uri.parse("content://backups.test/$name")
        shadowOf(activity.contentResolver).registerInputStreamSupplier(uri, file)
        (page as BackupFragment).picked(uri)
        val texts = listOf(R.string.exception_user_data_not_a_backup, R.string.confirm_import_user_data).map { s(it) }
        fun message() = ShadowDialog.getLatestDialog()?.takeIf { it.isShowing }?.findViewById<TextView>(android.R.id.message)?.text?.toString()
        until("$name answered: ${message()}") { message() in texts }
        return message()!!.also { ShadowDialog.getLatestDialog().dismiss() }
    }

    // a full cloud drive's: told that being asked to confirm means the backup is good, the user would reset the phone
    @Test
    @Uat("PR-82")
    fun anEmptyFileIsRefusedBeforeTheConfirmation() {
        open(SettingsRoute.Backup())
        assertEquals(s(R.string.exception_user_data_not_a_backup), said("empty") { ByteArray(0).inputStream() })
        assertEquals(s(R.string.confirm_import_user_data), said("old") { backupZip() })
    }

    private val full = Uri.parse("content://backups.test/full")

    // its size not known, so an old backup for all the page can tell
    private fun exportRefused(writing: BackupFragment.(Uri) -> Unit = BackupFragment::export) {
        shadowOf(activity.contentResolver).registerOutputStream(full, object : OutputStream() {
            override fun write(b: Int) = throw IOException(REFUSED)
        })
        (page as BackupFragment).writing(full)
    }

    // in a toast after the reason, two lines of it shown, the user would count on last month's backup
    @Test
    @Uat("PR-82")
    fun aPickedFileMaybeDamagedIsToldInADialog() {
        open(SettingsRoute.Backup())
        exportRefused()
        fun message() = ShadowDialog.getLatestDialog()?.takeIf { it.isShowing }?.findViewById<TextView>(android.R.id.message)?.text?.toString()
        until("told: ${message()}") { message() == "$REFUSED\n${s(R.string.backup_left_damaged)}" }
        ShadowDialog.getLatestDialog().dismiss()
    }

    @Test
    @Uat("PR-82")
    fun withThePageAwayItIsFirstInTheToast() {
        open(SettingsRoute.Backup())
        (page as BackupFragment).parentFragmentManager.beginTransaction().setMaxLifecycle(page, Lifecycle.State.CREATED).commitNow()
        exportRefused()
        until("told: ${ShadowToast.getTextOfLatestToast()}") { ShadowToast.getTextOfLatestToast() == "${s(R.string.backup_left_damaged)}\n$REFUSED" }
    }

    // the old files are deleted next: a zip cut short is not to be taken for their copy
    @Test
    @Uat("PR-101")
    fun theOldFilesCutShortAreToldInADialogUnderTheirTitle() {
        open(SettingsRoute.Backup())
        exportRefused(BackupFragment::exportKept)
        fun dialog() = ShadowDialog.getLatestDialog()?.takeIf { it.isShowing }
        fun message() = dialog()?.findViewById<TextView>(android.R.id.message)?.text?.toString()
        until("told: ${message()}") { message() == "$REFUSED\n${s(R.string.backup_left_damaged)}" }
        assertEquals(s(R.string.restore_kept), dialog()!!.findViewById<TextView>(androidx.appcompat.R.id.alertTitle)!!.text.toString())
        ShadowDialog.getLatestDialog().dismiss()
    }

    @Test
    @Uat("PR-101")
    fun theOldFilesAreWrittenWholeWithThePageAway() {
        open(SettingsRoute.Backup())
        File(activity.filesDir, ".youmo-kept/t/undo").apply { mkdirs() }.resolve("0").writeText("the user's")
        val kept = Uri.parse("content://backups.test/kept.zip")
        val zip = ByteArrayOutputStream()
        shadowOf(activity.contentResolver).registerOutputStream(kept, zip)
        (page as BackupFragment).parentFragmentManager.beginTransaction().setMaxLifecycle(page, Lifecycle.State.CREATED).commitNow()
        (page as BackupFragment).exportKept(kept)
        until("told: ${ShadowToast.getTextOfLatestToast()}") { ShadowToast.getTextOfLatestToast() == s(R.string.user_data_exported, "kept.zip") }
        ZipInputStream(zip.toByteArray().inputStream()).use {
            assertEquals("0/undo/0", it.nextEntry?.name)
            assertEquals("the user's", it.readBytes().decodeToString())
            assertNull(it.nextEntry)
        }
    }

    private companion object {
        const val REFUSED = "write failed: ENOSPC"
    }
}
