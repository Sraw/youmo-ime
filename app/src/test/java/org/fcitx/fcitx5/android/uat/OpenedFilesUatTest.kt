/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import android.content.Intent
import android.net.Uri
import android.os.Looper
import android.widget.TextView
import androidx.appcompat.app.AlertDialog
import androidx.navigation.fragment.NavHostFragment
import androidx.navigation.toRoute
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.data.RestoreAtStart
import org.fcitx.fcitx5.android.data.pack.PackImports
import org.fcitx.fcitx5.android.data.pinyin.CustomPhraseManager
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.InternalException
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.OpenedFile
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.ui.main.settings.PinyinCustomPhraseFragment
import org.fcitx.fcitx5.android.ui.main.settings.SettingsRoute
import org.fcitx.fcitx5.android.ui.main.settings.behavior.BackupFragment
import org.fcitx.fcitx5.android.ui.main.settings.behavior.PacksFragment
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.shadows.ShadowDialog
import org.robolectric.shadows.ShadowToast
import java.io.ByteArrayInputStream
import java.io.ByteArrayOutputStream
import java.time.Duration
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** Files of any name or type: picked on an import page, or opened with the app from a file manager. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class OpenedFilesUatTest : SettingsPageUat() {

    private fun zip(first: String) = ByteArrayOutputStream().also { out ->
        ZipOutputStream(out).use { z -> z.putNextEntry(ZipEntry(first)); z.write("{}".toByteArray()); z.closeEntry() }
    }.toByteArray()

    // as a file manager sends one: a MediaStore URI without the name, of a type it does not know
    private fun opened(bytes: ByteArray, uri: Uri = Uri.parse("content://media/external/downloads/7")): Uri {
        // read again by the page it opens
        shadowOf(activity.contentResolver).registerInputStreamSupplier(uri) { ByteArrayInputStream(bytes) }
        st.newIntent(Intent(activity, MainActivity::class.java).setAction(Intent.ACTION_VIEW).setDataAndType(uri, "application/octet-stream"))
        return uri
    }

    private fun message(d: AlertDialog) = d.findViewById<TextView>(android.R.id.message)?.text.toString()

    @Test
    @Uat("ST-372")
    fun aPackOpenedFromAFileManagerIsAskedAboutAndImportedOnThePacksPage() {
        val seen = ArrayList<Uri>()
        val importer = PackImports.importer
        PackImports.importer = { _, uri, _, _ ->
            seen += uri
            ImportResult.Refused(Refusal.NotAPack("test"))
        }
        try {
            val uri = opened(zip(PackManifest.NAME))
            val asked = dialog()
            assertEquals(s(R.string.whether_import_pack), message(asked))
            asked.getButton(android.content.DialogInterface.BUTTON_POSITIVE).performClick()
            until("the packs page") { page is PacksFragment }
            until("imported") { seen == listOf(uri) && PackImports.running.value == null }
        } finally {
            PackImports.importer = importer
            PackImports.reset()
        }
    }

    @Test
    fun withNoEngineAFileOpenedIsToldSoAndNothingIsAsked() {
        val made = MainActivity.Hooks.openedKind
        try {
            for (e in listOf(UnsatisfiedLinkError("no libyoumo_engine_ffi.so"), InternalException("panicked"))) {
                ShadowToast.reset()
                MainActivity.Hooks.openedKind = { _, _ -> throw e }
                opened(zip(PackManifest.NAME))
                until("told: $e") { ShadowToast.getTextOfLatestToast() == s(R.string.engine_unavailable_here) }
                assertTrue(ShadowDialog.getLatestDialog()?.isShowing != true)
            }
        } finally {
            MainActivity.Hooks.openedKind = made
        }
    }

    @Test
    @Uat("ST-372")
    fun aBackupOpenedFromAFileManagerOpensTheBackupPageWithIt() {
        val uri = opened(zip(OpenedFile.BACKUP_MANIFEST))
        until("the backup page") { page is BackupFragment }
        val nav = (activity.supportFragmentManager.findFragmentById(R.id.nav_host_fragment) as NavHostFragment).navController
        assertEquals(SettingsRoute.Backup(uri), nav.currentBackStackEntry?.toRoute<SettingsRoute.Backup>())
        // asked about on arrival: this one's manifest is no backup's
        fun title() = ShadowDialog.getLatestDialog()?.takeIf { it.isShowing }?.findViewById<TextView>(androidx.appcompat.R.id.alertTitle)?.text?.toString()
        until("asked: ${title()}") { title() == s(R.string.import_error) }
        ShadowDialog.getLatestDialog().dismiss()
        // the page's view made anew on the way back, not asked again
        open(SettingsRoute.Packs)
        activity.onBackPressedDispatcher.onBackPressed()
        until("back on the backup page") { page is BackupFragment }
        shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(2))
        assertTrue("asked again: ${title()}", ShadowDialog.getLatestDialog()?.isShowing != true)
    }

    @Test
    @Uat("ST-372")
    fun aBackupOpenedWhileARestoreIsPendingOnlyOpensTheBackupPage() {
        RestoreAtStart.pending = BackupPending(
            steps = listOf("settings"), turn = "t", settingsJson = null, inputMethodsJson = null, stillPending = true, reason = null,
            reasonItem = null, didSteps = false, fails = 1, canAbandon = false, abandoning = false, notBack = emptyList(), unreadable = false, kept = emptyList(),
        )
        try {
            opened(zip(OpenedFile.BACKUP_MANIFEST))
            until("the backup page") { page is BackupFragment && s(R.string.restore_again) in shown() }
            // the restart would have stopped the engine behind a loading dialog and ended the process
            shadowOf(Looper.getMainLooper()).idleFor(Duration.ofSeconds(2))
            assertTrue(page is BackupFragment)
            assertTrue("no dialog: ${shown()}", ShadowDialog.getLatestDialog()?.isShowing != true)
        } finally {
            RestoreAtStart.pending = null
        }
    }

    @Test
    @Uat("ST-372")
    fun aWordListOpenedIsStillAskedAboutAsADictionary() {
        opened("你好 ni'hao\n".toByteArray(), Uri.parse("content://media/external/downloads/words.txt"))
        assertEquals(s(R.string.whether_import_dict), message(dialog()))
    }

    /** The app is offered for every file of no type the file manager knows: one of no dictionary's name is no import. */
    @Test
    @Uat("ST-372")
    fun aFileOfNoImportsNameIsSaidNotToBeImportable() {
        opened("你好 ni'hao\n".toByteArray(), Uri.parse("content://media/external/downloads/notes.md"))
        until("refused") { ShadowToast.getTextOfLatestToast() == s(R.string.opened_file_not_importable) }
        assertTrue(ShadowDialog.getLatestDialog()?.isShowing != true)
        // no name at all: the dictionary import could not take it either
        val before = ShadowToast.shownToastCount()
        opened(byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47), Uri.parse("content://media/external/images/9"))
        until("refused again") { ShadowToast.shownToastCount() > before }
        assertEquals(s(R.string.opened_file_not_importable), ShadowToast.getTextOfLatestToast())
        assertTrue(ShadowDialog.getLatestDialog()?.isShowing != true)
    }

    @Test
    @Uat("WD-80")
    fun theTextImportsPickAnyFile() {
        for (route in listOf(SettingsRoute.PinyinCustomPhrase, SettingsRoute.CommonWords, SettingsRoute.VoiceWriting)) {
            open(route)
            // looked up each time: the menu is made anew once the page's file is read
            fun item() = shadowOf(activity).optionsMenu.let { menu ->
                (0 until menu.size()).map(menu::getItem).first { it.title.toString() == s(R.string.import_file) }
            }
            until("$route read") { item().isEnabled }
            // MenuItemImpl's own, what its button's tap calls
            val item = item()
            item.javaClass.getMethod("invoke").invoke(item)
            idle()
            val picker = shadowOf(activity).nextStartedActivity
            assertEquals("$route", Intent.ACTION_GET_CONTENT, picker?.action)
            assertEquals("$route", "*/*", picker?.type)
            activity.onBackPressedDispatcher.onBackPressed()
            idle()
        }
    }

    @Test
    @Uat("WD-80")
    fun aPhraseFileOfAnyNameImportsAndOneThatIsNoTextIsRefused() {
        try {
            open(SettingsRoute.PinyinCustomPhrase)
            idle()
            val named = Uri.parse("content://phrases.test/phrases.youmo")
            shadowOf(activity.contentResolver).registerInputStream(named, ByteArrayInputStream("sh,1=上海\n".toByteArray()))
            (page as PinyinCustomPhraseFragment).importPhrases(named)
            until("imported") { s(R.string.import_phrases_done, 1) in shown() }
            val picture = Uri.parse("content://phrases.test/shot")
            val png = byteArrayOf(0x89.toByte(), 0x50, 0x4E, 0x47, 0x0D, 0x0A, 0x1A, 0x0A, 0, 0, 0, 0x0D) + "sh,1=上海\n".toByteArray()
            shadowOf(activity.contentResolver).registerInputStream(picture, ByteArrayInputStream(png))
            (page as PinyinCustomPhraseFragment).importPhrases(picture)
            until("refused") { ShadowToast.getTextOfLatestToast() == s(R.string.import_not_text) }
        } finally {
            CustomPhraseManager.save(emptyList())
        }
    }
}
