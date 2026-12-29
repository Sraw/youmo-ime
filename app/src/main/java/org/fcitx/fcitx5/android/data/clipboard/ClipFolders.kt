/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.clipboard

import org.fcitx.fcitx5.android.data.clipboard.db.ClipFolderDao
import org.fcitx.fcitx5.android.engine.rs.RustClipFolders

/** 收藏's folders in their order, and the one each favourite is in, by its id; none for one in none. */
class ClipShelf(val folders: List<String> = emptyList(), val of: Map<Int, String> = emptyMap())

/** What came of naming a folder; its moves, deletion and undo say the same. [kept]: of the entry to go in the new one. */
class FolderNamed(val name: String, val said: Said, val kept: ClipboardManager.Favorited? = null) {
    /** [Gone]: there is no such folder any more; [Unwritten]: the database failed. */
    enum class Said { Done, There, Reserved, Invalid, Gone, Unwritten }
}

/** What a deleted folder's undo puts back; [cleared]: the clearings there had been, as none comes back after one. */
class DeletedFolder(val name: String, val at: Int, val made: Long, val ids: List<Int>, val cleared: Int)

/** Each folder is its name. Called within the transaction of what it is part of. */
internal class ClipFolders(private val dao: ClipFolderDao) {

    suspend fun shelf() = ClipShelf(dao.names(), dao.filed().associate { it.id to it.folder })

    /** False where there is one of the [name]. */
    suspend fun make(name: String, now: Long): Boolean {
        if (has(name)) return false
        dao.add(name, now)
        return true
    }

    suspend fun has(name: String) = name in dao.names()

    /** The favourite [id] into [folder], one there is, "" for none. False where it is in it. */
    suspend fun put(id: Int, folder: String): Boolean {
        if (folderOf(id) == folder) return false
        if (folder.isEmpty()) dao.unfile(id) else dao.file(id, folder)
        return true
    }

    suspend fun folderOf(id: Int) = dao.folderOf(id).orEmpty()

    /** The favourite [id], edited to be the same as another that goes, is in that one's folder where it had none. */
    suspend fun takeOver(id: Int, text: String, sensitive: Boolean) {
        if (folderOf(id).isEmpty()) dao.folderOfOther(id, text, sensitive)?.let { dao.file(id, it) }
    }

    suspend fun rename(old: String, name: String): FolderNamed.Said {
        val names = dao.names()
        return when {
            old !in names -> FolderNamed.Said.Gone
            name == old -> FolderNamed.Said.Done
            name in names -> FolderNamed.Said.There
            else -> {
                dao.rename(old, name)
                dao.refile(old, name)
                FolderNamed.Said.Done
            }
        }
    }

    suspend fun move(name: String, by: Int) {
        RustClipFolders.moved(dao.names(), name, by)?.let { inOrder(it) }
    }

    private suspend fun inOrder(names: List<String>) = names.forEachIndexed { i, name -> dao.place(name, i) }

    suspend fun delete(name: String, cleared: Int): DeletedFolder? {
        val at = dao.names().indexOf(name)
        val made = dao.made(name) ?: return null
        val ids = dao.filed().filter { it.folder == name }.map { it.id }
        dao.delete(name)
        dao.tidy()
        return DeletedFolder(name, at, made, ids, cleared)
    }

    /** Those put into another folder meanwhile stay there. */
    suspend fun undo(deleted: DeletedFolder, favorite: suspend (Int) -> Boolean) {
        val names = dao.names()
        if (deleted.name !in names) {
            dao.add(deleted.name, deleted.made)
            inOrder(names.toMutableList().apply { add(deleted.at.coerceAtMost(size), deleted.name) })
        }
        for (id in deleted.ids) if (dao.folderOf(id) == null && favorite(id)) dao.file(id, deleted.name)
    }

    /** After the phone's, a backup's that it has not. */
    suspend fun merge(names: List<String>, now: Long) = RustClipFolders.merged(dao.names(), names).forEach { dao.add(it, now) }

    suspend fun tidy() = dao.tidy()

    suspend fun clear() = clearMadeBefore(Long.MAX_VALUE)

    suspend fun clearMadeBefore(time: Long) {
        dao.deleteMadeBefore(time)
        dao.tidy()
    }
}
