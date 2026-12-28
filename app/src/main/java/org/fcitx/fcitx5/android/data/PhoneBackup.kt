/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import android.content.SharedPreferences
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.backup.RestorePlan
import org.fcitx.fcitx5.android.data.layout.ThemeLayoutsToList
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemePackFiles
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupExtraRoot
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupPending
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupRoot
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupRoots
import org.fcitx.fcitx5.android.engine.rs.ffi.BackupStep
import org.fcitx.fcitx5.android.engine.rs.ffi.Backups
import timber.log.Timber
import java.io.File
import java.io.IOException
import java.util.UUID

/** youmo-backup over the phone's directories. */
internal class PhoneBackup(private val dirs: UserDataManager.Dirs, prefs: () -> SharedPreferences = AppPrefs.getInstance()::store) {

    private val settings by lazy { PhoneSettings(prefs(), dirs.config) }

    // by RestorePlan's names; a backup's android/ entries go by the longest
    private val roots = mapOf(
        RestorePlan.PREFS to dirs.sharedPrefs,
        RestorePlan.DATABASES to dirs.dataBases,
        RestorePlan.EXTERNAL to dirs.external,
        RestorePlan.CONFIG to dirs.config,
        RestorePlan.DATA to dirs.data,
        RestorePlan.THEME to dirs.theme,
        RestorePlan.RECENTLY_USED to dirs.recentlyUsed,
        RECORDS to ThemeLayoutsToList.restoredFile().parentFile!!,
        RestorePlan.ENGINE to dirs.engine,
        RestorePlan.LAYOUTS to dirs.layouts,
    )

    // the external storage's while it is away too: what goes there waits for it
    private fun volume(root: File): Int = when {
        // a wrong place given on purpose, for a device's check that a restore across mounts is refused before it begins
        BuildConfig.DEBUG && File(dirs.volumes[0], "debug-one-volume").exists() -> 0
        root.startsWith(dirs.external) -> dirs.volumes.lastIndex
        else -> dirs.volumes.indexOfLast { it != null && root.startsWith(it) }.coerceAtLeast(0)
    }

    private fun root(dir: File) = BackupRoot(dir.path, volume(dir).toUInt())

    /** The settings and input methods as they are, for an undo. */
    fun local() = settings.local()

    /** The settings and input methods as a backup has them. */
    fun carried() = settings.carried()

    val backups = Backups(
        BackupRoots(
            root(dirs.engine), root(dirs.data), root(dirs.config), root(ThemePackFiles.folder(dirs.theme)), root(dirs.layouts),
            roots.filterKeys { it != RestorePlan.ENGINE && it != RestorePlan.LAYOUTS }.map { (name, dir) -> BackupExtraRoot(name, root(dir)) },
            dirs.volumes.map { it?.path },
        ),
        LAUNCH,
    )

    /** [block] over a staging [open] makes; let go of where either throws. */
    fun <O, T> restoring(open: Backups.(owner: String) -> O, block: Restoring.(O) -> T): T {
        dirs.volumes[0]!!.mkdirs()
        val restoring = Restoring(UUID.randomUUID().toString())
        return orDiscard(restoring) { block(backups.open(owner)) }
    }

    fun <T> orDiscard(restoring: Restoring, block: Restoring.() -> T): T = try {
        restoring.block()
    } catch (@Suppress("TooGenericExceptionCaught") e: Throwable) {
        runCatching { backups.discard(restoring.owner) }
        throw e
    }

    inner class Restoring(val owner: String) {

        private val homes = backups.tokenDirs(owner).map { it?.let(::File) }

        /** This restore's directory on the first volume; a step's source is under its place's volume's. */
        fun home(): File = homes[0]!!

        /** The files under a root, but for youmo-backup's own. */
        fun phone(root: String): List<String> {
            val dir = roots.getValue(root)
            return dir.walkTopDown().onEnter { !it.name.startsWith(OURS) }.filter { it.isFile }.map { it.toRelativeString(dir) }.toList()
        }

        /** [files], by name with where each is at [home], left to the engine to merge at its next start. */
        fun stash(files: Map<String, String>) = files.forEach { (name, src) ->
            val to = stashed(name)
            if (!to.exists()) File(home(), src).copyTo(to)
        }

        fun stashed(name: String) = File(home(), "$STAGING/words/$name")

        /** Everything read of a backup, on the volume it goes to: its path at that volume's home with the file. */
        fun staged(): List<Pair<String, File>> = homes.filterNotNull().flatMap { home ->
            File(home, STAGING).walkTopDown().drop(1).map { it.toRelativeString(home) to it }
        }

        /** A step's source, on whichever volume it is. */
        fun file(src: String): File = homes.filterNotNull().map { File(it, src) }.firstOrNull { it.exists() } ?: File(home(), src)

        fun prepare(steps: List<RestorePlan.Step>) = backups.prepare(owner, settings.local(), steps.map { step ->
            val volume = if (step.root == RestorePlan.PACKS) volume(dirs.theme) else volume(roots.getValue(step.root))
            step.src?.let { bring(it, volume) }
            BackupStep(step.src, step.root, step.rel)
        })

        // staged on the first volume, it could not be renamed into a place on another
        private fun bring(src: String, volume: Int) {
            val there = File(homes[volume] ?: return, src)
            if (volume != 0 && !there.exists() && !File(home(), src).copyRecursively(there)) throw IOException("cannot stage $src")
        }

        /** Done now, or where a step fails at the next start. */
        fun commit(): BackupPending = settle(backups.commit(owner))
    }

    /**
     * The steps a committed restore or undo leaves to the App, done; the engine's revert, for which it must be up, left to
     * the next start. One that fails is handed back at the next start.
     */
    fun settle(committed: BackupPending): BackupPending {
        var pending = committed
        while (true) {
            val step = pending.steps.firstOrNull { it != REVERT } ?: return pending
            try {
                if (backups.platformStepBegins(pending.turn, step)) {
                    if (step == "settings") settings.writeSettings(pending.settingsJson!!) else settings.writeInputMethods(pending.inputMethodsJson!!)
                }
                pending = backups.platformStepDone(pending.turn, step)
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                // its class alone: what it says may hold a setting's value
                Timber.w("restored %s not written: %s", step, e.javaClass.name)
                backups.platformStepFailed(pending.turn, dirs.volumes[0]!!.usableSpace < NO_ROOM)
                return backups.recover()
            }
        }
    }

    companion object {
        /** The directory of the records left for the next start. */
        const val RECORDS = "no_backup"

        /** The engine's own step: its 退回恢复前. */
        const val REVERT = "learning"

        const val STAGING = "staging"

        // a settings file not written with less left was for want of it
        private const val NO_ROOM = 1L shl 20

        const val OURS = ".youmo-"

        /** This process's, another each start. */
        private val LAUNCH = UUID.randomUUID().toString()
    }
}
