/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import android.content.Context
import androidx.annotation.VisibleForTesting
import androidx.preference.PreferenceManager
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.host.ConfigHome
import org.json.JSONException
import org.json.JSONObject
import timber.log.Timber
import java.io.File
import java.io.FileOutputStream
import java.io.IOException
import java.util.UUID
import kotlin.concurrent.thread

/**
 * What a restore left, seen to as the process starts, before its settings are read: a committed one done. Files alone are
 * looked at, and the library loaded only where there is a restore to do. No other thread is at them yet, as if youmo-backup's
 * lock were held.
 */
internal object RestoreAtStart {

    /** The restore or undo committed and not done, as last tried; null: none. */
    @Volatile
    var pending: BackupPending? = null
        set(value) {
            field = value
            changed?.invoke()
        }

    /** Told of each [pending], on any thread. */
    @Volatile
    var changed: (() -> Unit)? = null

    // before there is a log
    private val failed = mutableListOf<String>()

    fun log() {
        pending?.let { failed += "a restore not done: ${it.reason}, ${it.fails} starts" }
        failed.forEach { Timber.w(it) }
        failed.clear()
    }

    private const val RESTORE = ".youmo-restore"
    private const val UNDO = ".youmo-undo"
    private const val KEPT = ".youmo-kept"
    private const val TRASH = ".youmo-restore-trash"
    private const val CURRENT = "CURRENT"
    private const val DROP = "DROP"

    @VisibleForTesting
    internal var recover: (Context, File?) -> BackupPending = { context, external ->
        PhoneBackup(dirs(context, external)) { PreferenceManager.getDefaultSharedPreferences(context) }.run { settle(backups.recover()) }
    }

    fun run(context: Context, external: File? = context.getExternalFilesDir(null)) {
        val files = context.filesDir
        val volumes = listOfNotNull(files, external)
        // a backup's the app was killed over
        val written = backupsBeingWritten(context).listFiles().orEmpty()
        if (written.isNotEmpty()) thread(name = "backup-left") { written.forEach { it.deleteRecursively() } }
        if (volumes.all { v -> listOf(RESTORE, UNDO).none { File(v, it).exists() } && trash(v).isEmpty() }) return
        // a card's back whose restore was given up unread while it was out: its old files are kept, by youmo-backup
        val late = external != null && File(files, KEPT).exists() && listOf(RESTORE, UNDO).any { File(external, it).exists() }
        if (File(files, RESTORE).exists() || late) {
            try {
                pending = recover(context, external).takeIf { it.stillPending }
            } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
                // the library too: the app starts as it can, the journal left for the next start
                failed += "a restore not looked at: ${e.javaClass.name}"
            }
        } else {
            runCatching { clean(files, external) }.onFailure { failed += "a restore's snapshot not let go of: ${it.javaClass.name}" }
        }
        val left = volumes.flatMap(::trash)
        // a backup's gigabytes; youmo-backup may be deleting them too
        if (left.isNotEmpty()) thread(name = "restore-trash") { left.forEach { runCatching { it.deleteRecursively() } } }
    }

    private fun trash(volume: File) = File(volume, TRASH).listFiles().orEmpty().toList()

    // youmo-backup's clean with nothing committed: an expired snapshot, or one no undo is for
    private fun clean(files: File, external: File?) {
        external?.let { toss(it, File(it, RESTORE)) }
        val undo = File(files, UNDO)
        val current = File(undo, CURRENT)
        val drop = File(undo, DROP)
        val id = if (current.exists()) kept(current.readText()).takeIf { !drop.exists() } else null
        // first: with it gone none of the rest is an undo's
        if (id == null && current.exists() && !current.delete()) throw IOException("$CURRENT not deleted")
        drop.delete()
        for (volume in listOfNotNull(files, external)) {
            File(volume, UNDO).listFiles { f -> f.isDirectory && f.name != id }?.forEach { toss(volume, it) }
            // where empty
            if (id == null) File(volume, UNDO).delete()
        }
    }

    private fun kept(current: String): String? = try {
        JSONObject(current).takeIf { it.getInt("v") == 1 && System.currentTimeMillis() < it.getLong("expires") }?.getString("id")
    } catch (_: JSONException) {
        null
    }

    private fun toss(volume: File, dir: File) {
        if (!dir.exists()) return
        val trash = File(volume, TRASH).apply { mkdirs() }
        if (!dir.renameTo(File(trash, UUID.randomUUID().toString()))) throw IOException("${dir.name} not moved")
    }

    /** Whether a restore or an undo is committed: before youmo-backup is let at it, fcitx and the clipboard are to be closed. */
    fun committed(context: Context): Boolean = File(context.filesDir, RESTORE).listFiles().orEmpty().any { token -> STAGES.any { File(token, it).exists() } }

    private val STAGES = listOf("COMMITTED.json", "DONE.json", "ROLLBACK.json", "ROLLED_BACK.json", "LEFT.json")

    /** Whether a snapshot or a restore not done may hold what the user now clears. */
    fun mayHold(context: Context): Boolean = listOf(RESTORE, UNDO, KEPT).any { File(context.filesDir, it).exists() }

    /** The user's old files that a restore given up unread left. */
    fun keptAside(context: Context): List<File> =
        listOfNotNull(context.filesDir, context.getExternalFilesDir(null)).flatMap { File(it, KEPT).listFiles().orEmpty().toList() }

    /** Where the homes are, for a start that has to finish what [dirs] is restored to: they are settled only with the settings. */
    fun remember(context: Context, dirs: UserDataManager.Dirs) {
        val lines = listOf(dirs.config, dirs.data, dirs.theme).map { home ->
            val volume = dirs.volumes.indexOfLast { it != null && home.startsWith(it) }
            if (volume < 0) {
                // an earlier restore's would be read for this one's: none, and a start looks under files/
                val places = places(context)
                if (places.exists() && !places.delete()) throw IOException("the homes not noted")
                return
            }
            "$volume ${home.toRelativeString(dirs.volumes[volume]!!)}"
        }
        // on disk before the commit: without it a start looks under files/ for all of them
        val temp = File(context.noBackupFilesDir, "restore-places.new")
        FileOutputStream(temp).use { it.write(lines.joinToString("\n").encodeToByteArray()); it.fd.sync() }
        if (!temp.renameTo(places(context))) throw IOException("the homes not noted")
    }

    private fun places(context: Context) = File(context.noBackupFilesDir, "restore-places")

    @VisibleForTesting
    internal fun dirs(context: Context, external: File?): UserDataManager.Dirs {
        // away: what goes there waits
        val outside = external ?: File(context.cacheDir, "external.away")
        val homes = runCatching { places(context).readLines() }.getOrNull()?.takeIf { it.size == 3 }
            ?.map { File(if (it.startsWith("0 ")) context.filesDir else outside, it.substringAfter(' ')) }
            ?: listOf(ConfigHome.CONFIG, ConfigHome.DATA, ConfigHome.THEME).map { File(context.filesDir, it.name) }
        val data = context.applicationInfo.dataDir
        return UserDataManager.Dirs(
            File(data, "shared_prefs"), File(data, "databases"), outside, File(context.filesDir, RecentlyUsed.DIR_NAME), File(context.filesDir, "engine"),
            homes[0], homes[1], homes[2], layouts = CustomLayouts.dir(context), volumes = listOf(context.filesDir, external),
        )
    }
}
