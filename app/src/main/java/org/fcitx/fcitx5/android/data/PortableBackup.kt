/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import android.content.Context
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.backup.RestorePlan
import org.fcitx.fcitx5.android.data.clipboard.CLIPBOARD_DATABASE
import org.fcitx.fcitx5.android.data.clipboard.KeptFavorites
import org.fcitx.fcitx5.android.data.layout.CustomLayouts
import org.fcitx.fcitx5.android.data.pinyin.MergedDictionary
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeFilesManager
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.learn.LearningFiles
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupFavorite
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupNamedPath
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupOwn
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupSummary
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.errorRuntime
import org.fcitx.fcitx5.android.utils.versionCodeCompat
import timber.log.Timber
import java.io.File
import java.io.OutputStream
import java.util.UUID

/** 备份全部: a `.youmobackup`, which every platform restores what it has of. */
internal object PortableBackup {

    /**
     * Written whole in the App's cache first, then to [dest], which is closed.
     * @param learning BackupOp.Copy's, in place of the engine's own files; null: the files go as they are
     * @param favorites the clipboard's, of which a sensitive one is not written
     */
    fun export(
        dest: () -> OutputStream,
        created: Long,
        learning: ByteArray?,
        favorites: KeptFavorites,
        dirs: UserDataManager.Dirs = UserDataManager.appDirs,
        customs: List<Theme.Custom> = ThemeManager.getAllThemes().filterIsInstance<Theme.Custom>(),
        phone: PhoneBackup = PhoneBackup(dirs),
        written: (File) -> Unit = {},
    ): BackupSummary {
        if (!dirs.settled) errorRuntime(R.string.user_data_not_settled)
        val temp = File(backupsBeingWritten(appContext), UUID.randomUUID().toString())
        try {
            val packs = customs.mapIndexedNotNull { i, theme -> packed(theme, File(temp, "themes/$i")) }
            temp.mkdirs()
            val carried = phone.carried()
            val own = appContext.packageManager.getPackageInfo(appContext.packageName, 0)
            val out = File(temp, "backup")
            val summary = phone.backups.export(
                UserDataManager.phoneCaps(dirs),
                BackupOwn(
                    own.versionCodeCompat, own.packageName, created, carried.settingsJson, carried.inputMethodsJson,
                    favorites.items.map { BackupFavorite(PhoneSettings.whole(it.text), it.timestamp, it.sensitive, it.folder) }, favorites.folders,
                    packs, androids(picked(dirs, learning != null)),
                ),
                learning, out.path,
            )
            dest().use { to -> out.inputStream().use { it.copyTo(to) } }
            written(out)
            return summary
        } finally {
            temp.deleteRecursively()
        }
    }

    // for the other platforms: Android restores the theme's own files, so one that will not pack fails nothing
    private fun packed(theme: Theme.Custom, dir: File): BackupNamedPath? = runCatching { ThemeFilesManager.packInto(theme, dir) }
        .map { BackupNamedPath(PhoneSettings.whole(theme.name), dir.path) }
        .getOrElse {
            Timber.w("theme not packed for other platforms: %s", it.javaClass.name)
            null
        }

    // youmo-backup makes a directory of each file's path, so only the empty ones are named
    private fun androids(picked: List<Pair<String, File>>) = picked
        .filterIndexed { i, (name, file) -> if (name.endsWith('/')) file.isDirectory && picked.getOrNull(i + 1)?.first?.startsWith(name) != true else true }
        .map { (name, file) -> BackupNamedPath(name.removeSuffix("/"), file.path) }

    /**
     * What of the phone's is backed up but the clipboard, by the names 0.7.1's zip had: a directory's ends in `/`, what is
     * in it next. [copied]: the engine gave a copy of the learning, so what that is made of stays.
     */
    fun picked(dirs: UserDataManager.Dirs, copied: Boolean): List<Pair<String, File>> = buildList {
        // how this install's downloads from Play went: another's would not ask for its pack
        tree(dirs.sharedPrefs, RestorePlan.PREFS) { it.name == PLAY_PACK_PREFS }
        tree(dirs.dataBases, RestorePlan.DATABASES) { it.name.startsWith(CLIPBOARD_DATABASE) || it.name.startsWith(RestorePlan.FAVORITES) }
        // rebuilt after a restore, and as large as the dictionaries
        val compiled = MergedDictionary::isCompiled
        val old = dirs.moved.map { (name, _) -> File(dirs.external, name) }.toSet()
        tree(dirs.external, RestorePlan.EXTERNAL, skipDir = { it in old }, skip = compiled)
        // the move's mark left out
        for ((name, dir) in dirs.moved) {
            if (dir.isDirectory) tree(dir, "${RestorePlan.EXTERNAL}/$name") { compiled(it) || it.name == ConfigHome.MOVED }
        }
        // left out: a compacting log, the phone's own backups, and where [copied] its source files and old logs
        if (dirs.engine.isDirectory) {
            // else a restore of the bare record would reread what was forgotten since
            val oldLogsRead = File(dirs.engine, LearningFiles.TABLE_LOGS_READ).exists()
            tree(dirs.engine, RestorePlan.ENGINE) { f ->
                val path = f.relativeTo(dirs.engine).path
                f.name.endsWith(".compacting") || path.substringBefore(File.separatorChar) in RestorePlan.OWN_DIRS || isItem(path) || LearningFiles.isThisPhones(path) ||
                    (copied && (path in LEARNED_FROM || RestorePlan.isKeptAside(path))) || ((copied || oldLogsRead) && RestorePlan.isOldLog(path))
            }
        }
        // not a half-written one
        if (dirs.layouts.isDirectory) tree(dirs.layouts, CustomLayouts.DIR, skipDir = { true }) { !CustomLayouts.backedUp(it) }
    }

    private fun MutableList<Pair<String, File>>.tree(dir: File, name: String, skipDir: (File) -> Boolean = { false }, skip: (File) -> Boolean = { false }) {
        add("$name/" to dir)
        // .youmo-: youmo-backup's own, a snapshot for the undo
        dir.walkTopDown().onEnter { it == dir || !(it.name.startsWith(PhoneBackup.OURS) || skipDir(it)) }
            .filter { it != dir && !it.name.startsWith(PhoneBackup.OURS) }
            .forEach { f ->
                val path = "$name/${f.relativeTo(dir).path}"
                if (f.isDirectory) add("$path/" to f) else if (f.isFile && !skip(f)) add(path to f)
            }
    }

    // the Play build's PlayTextPack.PREFS
    private const val PLAY_PACK_PREFS = "play_text_pack.xml"

    // items of their own every platform restores; a part is an import half-written
    private fun isItem(path: String) =
        path == AUX_CODE || (path.startsWith("$AUX_CODE.") && path.endsWith(".part")) || path.substringBefore(File.separatorChar) == SCHEMES

    // the engine's aux_code::IMPORTED
    private const val AUX_CODE = "auxcode.txt"

    // own_schemes::DIR
    private const val SCHEMES = "shuangpin"

    private val LEARNED_FROM = setOf(LearningFiles.LOG, RestorePlan.OLD_MARKER, RestorePlan.OLD_PINS_MOVED, LearningFiles.TABLE_LOGS_READ)
}

/** Outside the object, which the app's start must not make: what is there at a start, a killed backup left. */
internal fun backupsBeingWritten(context: Context) = File(context.cacheDir, "export")
