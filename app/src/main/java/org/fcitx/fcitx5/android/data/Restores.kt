/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import android.content.Context
import androidx.annotation.VisibleForTesting
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.launch
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.clipboard.CLIPBOARD_DATABASE
import org.fcitx.fcitx5.android.data.clipboard.ClipboardManager
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.pinyin.ImportedDictionaries
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupUndoInfo
import org.fcitx.fcitx5.android.input.layout.CustomLayoutFiles
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber
import java.io.File
import java.io.OutputStream
import java.nio.file.Files
import java.util.UUID
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** What can be done about a restore once committed. Those that change the phone's files want fcitx and the clipboard closed, and the process restarted after. */
internal object Restores {

    private const val HOST_CLIENT = "Restores"

    // the clipboard cleared while a restore not done held the old one, which giving it up brings back; then to be cleared again.
    // When: all of it (0: never), and 最近; a restore that leaves the clipboard alone has there what was added since
    private fun cleared(context: Context) = File(context.noBackupFilesDir, "clipboard-cleared")
    private fun toClear(context: Context) = File(context.noBackupFilesDir, "clipboard-to-clear")

    // which file the clipboard was before the restore or undo under way: another in its place now, that one is held to come back
    private fun clipboardWas(context: Context) = File(context.noBackupFilesDir, "clipboard-was")

    private fun clipboardNow(context: Context): String? =
        runCatching { Files.getAttribute(context.getDatabasePath(CLIPBOARD_DATABASE).toPath(), "unix:ino").toString() }.getOrNull()

    /** Before a restore or an undo is committed. */
    fun noteClipboard(context: Context) {
        val now = clipboardNow(context)
        if (now == null) clipboardWas(context).delete() else clipboardWas(context).writeText(now)
    }

    private fun clipboardReplaced(context: Context): Boolean {
        val was = runCatching { clipboardWas(context).readText() }.getOrNull() ?: return false
        return was != clipboardNow(context)
    }

    private fun phone() = PhoneBackup(UserDataManager.appDirs)

    private fun tried(pending: BackupPending) = pending.also { RestoreAtStart.pending = it.takeIf { p -> p.stillPending } }

    // the packs of the restore that can be undone, put in place with it: the start after lists their boards as layouts
    internal fun packs(context: Context) = File(context.noBackupFilesDir, "restored-packs")

    // those layouts, for the start after the undo to delete
    private fun layoutsToDrop(context: Context) = File(context.noBackupFilesDir, "layouts-to-drop")

    /** What is committed taken on; the process to be restarted where that [BackupPending.didSteps]. */
    fun recover(): BackupPending = phone().run {
        ThemeLayoutsToList.awaitStart(restoring = true)
        AppPrefs.getInstance().held({ !it.didSteps }) { tried(synchronized(ImportedDictionaries) { settle(backups.recover()) }) }
    }

    /** The last restore that can be undone. */
    fun undoInfo(context: Context): BackupUndoInfo? = if (RestoreAtStart.mayHold(context)) phone().backups.undoInfo() else null

    fun undo(context: Context): BackupPending = phone().run {
        noteClipboard(context)
        replacing(context) { settle(backups.undo(UUID.randomUUID().toString(), local())) }
    }

    /** The phone as before the restore that could not be done. */
    fun abandon(context: Context): BackupPending = phone().run {
        // before: killed as it goes back, the next start ends that and clears
        cleared(context).renameTo(toClear(context))
        try {
            replacing(context) { settle(backups.abandon()) }
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            toClear(context).renameTo(cleared(context))
            throw e
        }
    }

    // the settings' file may be among them: what the start still writes is ended or dropped first, and nothing written after
    private fun replacing(context: Context, back: () -> BackupPending): BackupPending {
        ThemeLayoutsToList.awaitStart(restoring = true)
        ThemeLayoutsToList.dropStart()
        importedUserDataMarker(context).createNewFile()
        RestoreAtStart.remember(context, UserDataManager.appDirs)
        val drop = layoutsToDrop(context)
        // there: an undo is given up
        if (!drop.delete()) noteLayouts(context, drop)
        return try {
            AppPrefs.getInstance().held { tried(synchronized(ImportedDictionaries, back)) }
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            drop.delete()
            throw e
        }
    }

    private fun noteLayouts(context: Context, drop: File) {
        val packs = runCatching { packs(context).readLines() }.getOrNull() ?: return
        val made = CustomLayouts.record(CustomLayouts.dir(context)).made.filter { it.file in packs }
        if (made.isNotEmpty()) drop.writeText(made.joinToString("\n") { it.line })
    }

    // of the restore's packs, but the phone's own back in their places and those the user changed
    @VisibleForTesting
    internal fun dropLayouts(context: Context) {
        val drop = layoutsToDrop(context).takeIf { it.exists() } ?: return
        val dir = CustomLayouts.dir(context)
        val own = CustomLayouts.record(dir).made.map { it.id to it.digest }
        for (made in CustomLayoutFiles.record(drop.readText()).made.filter { it.id to it.digest !in own }) {
            val file = File(dir, CustomLayoutFiles.fileName(made.id)).takeIf { it.isFile } ?: continue
            if (CustomLayoutFiles.digest(file.readBytes()) == made.digest) CustomLayouts.delete(made.id, dir)
        }
        // an undo not over may yet be given up, which looks for it
        if (RestoreAtStart.committed(context)) drop.writeText("") else drop.delete()
    }

    /** [RestoreAtStart.keptAside] as a zip, each restore's by its name. */
    fun exportKept(context: Context, dest: OutputStream) = ZipOutputStream(dest.buffered()).use { zip ->
        RestoreAtStart.keptAside(context).forEachIndexed { i, dir ->
            dir.walkTopDown().filter { it.isFile }.forEach { file ->
                zip.putNextEntry(ZipEntry("$i/${file.toRelativeString(dir)}"))
                file.inputStream().use { it.copyTo(zip) }
            }
        }
    }

    fun dropKept() = phone().backups.dropKept()

    fun clipboardCleared(context: Context, all: Boolean) {
        if (!RestoreAtStart.mayHold(context)) return
        // of a clipboard held aside all is older than this, whatever its clips' times say: they run ahead of a clock set back
        val now = if (clipboardReplaced(context)) Long.MAX_VALUE else System.currentTimeMillis()
        if (RestoreAtStart.committed(context)) cleared(context).run { writeText("${if (all) now else times(this).first} $now") }
        dropUndo(context)
    }

    private fun times(note: File): Pair<Long, Long> {
        val times = runCatching { note.readText().split(' ').map { it.toLong() } }.getOrDefault(emptyList())
        return (times.getOrNull(0) ?: 0) to (times.getOrNull(1) ?: 0)
    }

    /** Before the clipboard opens: the favourites an earlier restore left to be merged, back with a giving up, were cleared too. */
    fun beforeClipboard(context: Context) {
        if (times(toClear(context)).first > 0) ClipboardManager.dropFavoritesToMerge(context)
    }

    /** The user cleared what the last restore's snapshot may hold: no undo brings it back. Old files kept aside are told of, not deleted. */
    fun dropUndo(context: Context) {
        if (!RestoreAtStart.mayHold(context)) return
        FcitxApplication.getInstance().coroutineScope.launch(Dispatchers.IO) {
            runCatching { phone().backups.dropUndo() }.onFailure { Timber.w("a restore's snapshot not dropped: %s", it.javaClass.name) }
            if (RestoreAtStart.keptAside(context).isNotEmpty()) withContext(Dispatchers.Main) { context.toast(R.string.restore_kept_may_hold) }
        }
    }

    @VisibleForTesting
    internal fun dropWhatIsOver(context: Context) {
        val committed = RestoreAtStart.committed(context)
        if (!committed) cleared(context).delete()
        // the engine's revert alone left: the files are back
        if (!committed || RestoreAtStart.pending?.run { reason == null && steps == listOf(PhoneBackup.REVERT) } == true) {
            runCatching { dropLayouts(context) }.onFailure { Timber.w("a restore's layouts not deleted: %s", it.javaClass.name) }
        }
    }

    /** What an undo or a restore given up leaves to the engine and the clipboard, once each is up. */
    fun afterStart(context: Context) {
        dropWhatIsOver(context)
        // at once, though something else is not back yet: later it would take what the user adds from now on
        val again = toClear(context)
        if (again.exists()) FcitxApplication.getInstance().coroutineScope.launch(Dispatchers.IO) {
            val (all, recent) = times(again)
            ClipboardManager.clearBefore(all, recent)
            dropUndo(context)
            again.delete()
        }
        val pending = RestoreAtStart.pending?.takeIf { PhoneBackup.REVERT in it.steps } ?: return
        FcitxApplication.getInstance().coroutineScope.launch(Dispatchers.IO) { revert(pending) }
    }

    private suspend fun revert(pending: BackupPending) {
        val backups = phone().backups
        val fcitx = HostDaemon.connect(HOST_CLIENT)
        try {
            val done = !backups.platformStepBegins(pending.turn, PhoneBackup.REVERT) || (fcitx.runOnReady { learning(BackupOp.Revert) } as? BackupResult)?.ok == true
            if (done) tried(backups.platformStepDone(pending.turn, PhoneBackup.REVERT)) else backups.platformStepFailed(pending.turn, false)
        } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
            Timber.w("the learning not reverted: %s", e.javaClass.name)
            backups.platformStepFailed(pending.turn, false)
        } finally {
            HostDaemon.disconnect(HOST_CLIENT)
        }
    }
}
