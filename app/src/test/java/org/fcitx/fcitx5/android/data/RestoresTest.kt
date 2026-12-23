/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import androidx.core.content.edit
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.backup.RestorePlan
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.core.startedAgain
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.input.keyboard.canvas.BuiltInLayouts
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.prefs.HeldStore
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import kotlinx.coroutines.runBlocking
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import kotlin.concurrent.thread
import java.io.ByteArrayOutputStream
import java.io.File
import java.util.concurrent.Executor
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class RestoresTest {

    private val app get() = FcitxApplication.getInstance()
    private val background = ThemeLayoutsToList.background

    @Before
    fun storage() = phoneStorage()

    @After
    fun asItWas() {
        ThemeLayoutsToList.background = background
        RestoreAtStart.pending = null
        startedAgain()
        importedUserDataMarker(app).delete()
        CustomLayouts.forgetAll()
    }

    @Test
    fun anUndoGivesBackThePhonesSettingsWhateverTheStartStillWrites() {
        val dirs = UserDataManager.appDirs
        val name = "settings.xml"
        // the store's own file, as the app's is at its place on a phone
        val store = HeldStore(app.getSharedPreferences("settings", 0))
        val prefs = AppPrefs(store)
        val file = File(dirs.sharedPrefs, name)
        store.edit(commit = true) { putString("who", "the phone's") }
        PhoneBackup(dirs).restoring({ begin(it) }) {
            File(home(), "p").writeText("<map><string name=\"who\">the backup's</string></map>")
            prepare(listOf(RestorePlan.Step("p", RestorePlan.PREFS, name)))
            commit()
        }
        assertTrue(file.readText().contains("the backup's"))
        // the app started again, the backup's in its memory; its start lists the packs' boards, then writes a setting
        store.edit(commit = true) { putString("who", "the backup's") }
        var listed = false
        ThemeLayoutsToList.background = Executor { list ->
            thread {
                Thread.sleep(300)
                listed = true
                list.run()
            }
        }
        ThemeLayoutsToList.atStart(emptyList()) { error("nothing to switch") }
        prefs.held { Restores.undo(app) }
        assertTrue("the listing is waited for", listed)
        store.edit { putInt("pid", 1) }
        store.edit(commit = true) { putInt("pid", 2) }
        assertTrue(file.readText(), file.readText().contains("the phone's"))
        assertFalse(file.readText().contains("pid"))
    }

    @Test
    fun theAppsOwnSettingsAreHeldByAnUndoAndWrittenAgainWhereItIsRefused() {
        val seen = AppPrefs.getInstance().internal.introSeen
        assertTrue(runCatching { Restores.undo(app) }.isFailure)
        assertFalse("refused: there is none", HeldStore.held)
        PhoneBackup(UserDataManager.appDirs).restoring({ begin(it) }) {
            File(home(), "p").writeText("x")
            prepare(listOf(RestorePlan.Step("p", RestorePlan.PREFS, "other.xml")))
            commit()
        }
        Restores.undo(app)
        assertTrue(HeldStore.held)
        seen.setValue("after")
        assertFalse(seen.getValue() == "after")
    }

    private fun layout(id: String, name: String) = BuiltInLayouts(app).text("qwerty")!!
        .replaceFirst("id=\"qwerty\"", "id=\"$id\" based-on=\"qwerty\"").replaceFirst(Regex("name=\"[^\"]*\""), "name=\"$name\"")

    private fun listed(dir: File, id: String, name: String, pack: String) {
        val text = layout(id, name)
        CustomLayouts.save(id, text, dir)
        CustomLayouts.recordConverted(listOf(CustomLayoutFiles.Made(id, "qwerty", CustomLayoutFiles.digest(text.encodeToByteArray()), pack).line), dir)
    }

    private fun oldZip(vararg files: Pair<String, String>) = ByteArrayOutputStream().also { out ->
        ZipOutputStream(out).use { z ->
            val metadata = """{"packageName":"${BuildConfig.APPLICATION_ID}","versionCode":${BuildConfig.VERSION_CODE},"versionName":"1","exportTime":0}"""
            for ((name, text) in listOf("metadata.json" to metadata) + files) {
                z.putNextEntry(ZipEntry(name))
                z.write(text.encodeToByteArray())
            }
        }
    }.toByteArray().inputStream()

    @Test
    fun anUndoTakesBackTheLayoutsMadeOfTheBackupsPacks() {
        val dirs = UserDataManager.appDirs
        listed(dirs.layouts, "a", "the phone's", "薄荷")
        val theme = File("../lib/keyboard-scene/src/commonMain/themes/deep-blue.xml").readText().replaceFirst("name=\"deep-blue\"", "name=\"薄荷\"")
        UserDataManager.import(oldZip("external/theme/v4/薄荷/theme.xml" to theme), dirs).getOrThrow()
        // the start after; then the user's own
        listed(dirs.layouts, "a", "the backup's", "薄荷")
        listed(dirs.layouts, "b", "the backup's", "薄荷")
        listed(dirs.layouts, "c", "imported since", "海")
        CustomLayouts.save("d", layout("d", "made since"), dirs.layouts)
        Restores.undo(app)
        val committed = File(app.filesDir, ".youmo-restore/t/COMMITTED.json").apply { parentFile!!.mkdirs(); writeText("{}") }
        try {
            val left = BackupPending(
                steps = listOf("settings", PhoneBackup.REVERT), turn = "t", settingsJson = null, inputMethodsJson = null, stillPending = true, reason = null,
                reasonItem = null, didSteps = false, fails = 0, canAbandon = false, abandoning = false, notBack = emptyList(), unreadable = false, kept = emptyList(),
            )
            RestoreAtStart.pending = left
            Restores.dropWhatIsOver(app)
            assertTrue("not all back yet", CustomLayouts.list(dirs.layouts).any { it.id == "b" })
            // as after nearly every undo: the learning is the engine's to take back
            RestoreAtStart.pending = left.copy(steps = listOf(PhoneBackup.REVERT))
            Restores.dropWhatIsOver(app)
            assertEquals(
                listOf("a" to "the phone's", "c" to "imported since", "d" to "made since"),
                CustomLayouts.list(dirs.layouts).map { it.id to it.name }.sortedBy { it.first },
            )
            // once: one picked since stays
            listed(dirs.layouts, "b", "the backup's", "薄荷")
        } finally {
            committed.parentFile!!.parentFile!!.deleteRecursively()
        }
        Restores.dropWhatIsOver(app)
        assertTrue(CustomLayouts.list(dirs.layouts).any { it.id == "b" })
        assertFalse(File(app.noBackupFilesDir, "layouts-to-drop").exists())
    }

    // what comes back with a giving up is all older than the clearing, though its clips are dated ahead of the clock
    private fun assertAllClearedAfter(replaced: () -> Unit) {
        val database = app.getDatabasePath("clbdb")
        // the phone's own there, and closed as for a restore
        runBlocking {
            ClipboardManager.reopenDatabase()
            ClipboardManager.closeDatabase()
        }
        assertTrue(database.isFile)
        val committed = File(app.filesDir, ".youmo-restore/t/COMMITTED.json")
        try {
            replaced()
            committed.apply { parentFile!!.mkdirs() }.writeText("{}")
            Restores.clipboardCleared(app, all = true)
            assertEquals("${Long.MAX_VALUE} ${Long.MAX_VALUE}", File(app.noBackupFilesDir, "clipboard-cleared").readText())
        } finally {
            committed.parentFile!!.parentFile!!.deleteRecursively()
            database.delete()
            runBlocking { ClipboardManager.reopenDatabase() }
        }
    }

    private fun restoreAClipboard() {
        UserDataManager.import(oldZip("databases/clbdb" to "the backup's"), UserDataManager.appDirs).getOrThrow()
        assertEquals("the backup's", app.getDatabasePath("clbdb").readText())
    }

    @Test
    fun theClipboardClearedAfterARestoreReplacedItIsAllClearedAgain() = assertAllClearedAfter(::restoreAClipboard)

    @Test
    fun theClipboardClearedAfterAnUndoReplacedItIsAllClearedAgain() = assertAllClearedAfter {
        restoreAClipboard()
        Restores.undo(app)
        assertFalse(app.getDatabasePath("clbdb").readText() == "the backup's")
    }

    // a giving up may wait weeks for room or a card: cleared then, it would take what was added since
    @Test
    fun theClipboardClearedIsClearedAgainThoughTheGivingUpIsNotOver() {
        val again = File(app.noBackupFilesDir, "clipboard-to-clear").apply { writeText("1 1") }
        val left = File(app.filesDir, ".youmo-restore/t/LEFT.json").apply { parentFile!!.mkdirs(); writeText("{}") }
        try {
            Restores.afterStart(app)
            val until = System.currentTimeMillis() + 10_000
            while (again.exists() && System.currentTimeMillis() < until) Thread.sleep(10)
            assertFalse(again.exists())
        } finally {
            left.parentFile!!.parentFile!!.deleteRecursively()
        }
    }
}
