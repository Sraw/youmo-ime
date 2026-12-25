/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.quickphrase

import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.core.withEngineLibrary
import org.fcitx.fcitx5.android.engine.platform.jvm.replaceFile
import org.fcitx.fcitx5.android.engine.rs.RustQuickPhrases
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.host.QuickPhraseFiles
import org.fcitx.fcitx5.android.host.QuickPhraseMine
import org.fcitx.fcitx5.android.host.QuickPhraseStore
import org.fcitx.fcitx5.android.utils.appContext
import java.io.File
import java.io.IOException
import timber.log.Timber

/** Each change rereads and rewrites the files whole, so the page and the keyboard never lose each other's changes. */
object QuickPhraseManager {

    val BUILT_IN = listOf("emoji.mb", "emoji-eac.mb", "latex.mb")

    private const val DISABLE = ".disable"

    enum class Put { Saved, Duplicate }

    private fun dir(): File = File(HostConfigDir.inUse(ConfigHome.DATA).dir, QuickPhraseBook.DIR)

    // none while fcitx's data is not settled: saved then, it would be lost at the next start
    private fun dirToSave(): File {
        val home = HostConfigDir.inUse(ConfigHome.DATA)
        if (!home.writable) throw IOException(appContext.getString(R.string.user_data_not_settled))
        return File(home.dir, QuickPhraseBook.DIR)
    }

    private fun changing(dir: File): RustQuickPhrases {
        fun file(name: String) = File(dir, name).takeIf {
            // a stat the external storage fails reads as no file, and the change would be written over the user's: trust a listing
            it.isFile || dir.list()?.contains(name) == true && throw IOException("cannot read $it")
        }
        return RustQuickPhrases(file(QuickPhraseBook.MINE)?.readBytes(), file(QuickPhraseBook.USED)?.readText())
    }

    // synchronized as the writes are: one between the two reads would pair the new list with old times
    @Synchronized
    fun load(dir: File = dir()): List<QuickPhraseEntry> = loadAll(dir).entries

    @Synchronized
    fun loadAll(dir: File = dir()): QuickPhraseMine = withEngineLibrary {
        val mine = File(dir, QuickPhraseBook.MINE).takeIf { it.isFile }?.readBytes()?.let(QuickPhraseFiles::readMine) ?: QuickPhraseMine.EMPTY
        val used = File(dir, QuickPhraseBook.USED).takeIf { it.isFile }?.readText()?.let(QuickPhraseFiles::parseUsed).orEmpty()
        QuickPhraseMine(QuickPhraseFiles.ordered(mine.entries, used), mine.folders)
    }

    /** A duplicate is refused ([Put.Duplicate]); if [old] is gone meanwhile (deleted from the keyboard), [new] is added. */
    @Synchronized
    fun put(old: QuickPhraseEntry?, new: QuickPhraseEntry, now: Long = System.currentTimeMillis(), dir: File? = null): Put {
        val target = dir ?: dirToSave()
        write(target, changing(target).put(old, new, now) ?: return Put.Duplicate)
        return Put.Saved
    }

    @Synchronized
    fun remove(entry: QuickPhraseEntry, dir: File? = null): QuickPhraseStore.Removed? {
        val target = dir ?: dirToSave()
        val (left, removed) = changing(target).remove(entry) ?: return null
        write(target, left)
        return removed
    }

    /** One the same added meanwhile is kept ([Put.Duplicate]). */
    @Synchronized
    fun restore(removed: QuickPhraseStore.Removed, dir: File? = null): Put {
        val target = dir ?: dirToSave()
        write(target, changing(target).restore(removed) ?: return Put.Duplicate)
        return Put.Saved
    }

    @Synchronized
    fun markUsed(entry: QuickPhraseEntry, at: Long, dir: File? = null) {
        val target = dir ?: dirToSave()
        write(target, changing(target).used(entry, at) ?: return)
    }

    @Synchronized
    fun addFolder(name: String, dir: File? = null): Boolean {
        // the Rust store takes any name: one with a line break or too long would break mine's folder line
        require(QuickPhraseFiles.validFolder(name)) { "no folder name: $name" }
        val target = dir ?: dirToSave()
        write(target, changing(target).addFolder(name) ?: return false)
        return true
    }

    @Synchronized
    fun renameFolder(old: String, new: String, dir: File? = null): Boolean {
        require(QuickPhraseFiles.validFolder(new)) { "no folder name: $new" }
        val target = dir ?: dirToSave()
        write(target, changing(target).renameFolder(old, new) ?: return false)
        return true
    }

    /** Its entries are kept out of any folder; returns how many, or -1 if absent. */
    @Synchronized
    fun deleteFolder(name: String, dir: File? = null): Int {
        val target = dir ?: dirToSave()
        val (left, moved) = changing(target).deleteFolder(name) ?: return -1
        write(target, left)
        return moved
    }

    @Synchronized
    fun import(bytes: ByteArray, dir: File? = null): QuickPhraseStore.Imported {
        val target = dir ?: dirToSave()
        val (all, imported) = changing(target).import(bytes)
        if (all != null) write(target, all)
        return imported
    }

    /** Desktop fcitx5 reads it too, a note after its key (`#wz｜百度`). */
    fun export(dir: File = dir()): String = loadAll(dir).let { QuickPhraseFiles.formatMine(it.entries, it.folders) }

    fun builtInOn(name: String, dir: File = dir()): Boolean = !File(dir, name + DISABLE).exists()

    @Synchronized
    fun setBuiltIn(name: String, on: Boolean, dir: File? = null) {
        require(name in BUILT_IN) { "no built-in table $name" }
        val target = dir ?: dirToSave()
        val file = File(target, name + DISABLE)
        if (on) {
            if (file.exists() && !file.delete()) throw IOException("cannot delete $file")
        } else {
            target.mkdirs()
            if (!file.exists() && !file.createNewFile()) throw IOException("cannot create $file")
        }
    }

    private fun write(dir: File, all: RustQuickPhrases.Write) {
        all.mine?.let { replace(dir, QuickPhraseBook.MINE, it) }
        // when each was last used only orders them: the phrases are saved without it
        try {
            replace(dir, QuickPhraseBook.USED, all.used)
        } catch (e: IOException) {
            Timber.w(e, "when the quick phrases were used not written")
        }
    }

    private fun replace(dir: File, name: String, text: String) {
        dir.mkdirs()
        val file = File(dir, name)
        replaceFile(file, File(file.path + ".new")) { it.writeText(text) }
    }
}
