/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.clipboard.db

import androidx.room.Dao
import androidx.room.Query
import androidx.room.RoomDatabase
import androidx.room.SkipQueryVerification
import androidx.sqlite.db.SupportSQLiteDatabase

/** A favourite's [id] with the folder it is in. */
data class Filed(val id: Int, val folder: String)

/**
 * 收藏's folders, in tables Room does not know: an entity of them would want a new version of the file, which an older app
 * opens empty. Their writes invalidate no paging source, and clearAllTables passes over them.
 */
@Dao
@SkipQueryVerification
interface ClipFolderDao {
    @Query("SELECT name FROM $FOLDERS ORDER BY place")
    suspend fun names(): List<String>

    /** The last; nothing where there is one of the [name]. */
    @Query("INSERT OR IGNORE INTO $FOLDERS (name, place, made) SELECT :name, COALESCE(MAX(place) + 1, 0), :made FROM $FOLDERS")
    suspend fun add(name: String, made: Long)

    @Query("SELECT made FROM $FOLDERS WHERE name=:name")
    suspend fun made(name: String): Long?

    @Query("UPDATE $FOLDERS SET place=:place WHERE name=:name")
    suspend fun place(name: String, place: Int)

    @Query("UPDATE $FOLDERS SET name=:to WHERE name=:name")
    suspend fun rename(name: String, to: String)

    @Query("UPDATE $FILED SET folder=:to WHERE folder=:name")
    suspend fun refile(name: String, to: String)

    @Query("DELETE FROM $FOLDERS WHERE name=:name")
    suspend fun delete(name: String)

    @Query("DELETE FROM $FOLDERS WHERE made<:time")
    suspend fun deleteMadeBefore(time: Long)

    @Query("SELECT f.id, f.folder FROM $FILED f JOIN ${ClipboardEntry.TABLE_NAME} c ON c.id=f.id WHERE c.pinned=1 AND c.deleted=0")
    suspend fun filed(): List<Filed>

    @Query("SELECT folder FROM $FILED WHERE id=:id")
    suspend fun folderOf(id: Int): String?

    // of the favourites an edit is about to make one with [id]
    @Query(
        "SELECT f.folder FROM $FILED f JOIN ${ClipboardEntry.TABLE_NAME} c ON c.id=f.id " +
            "WHERE c.id<>:id AND c.text=:text AND c.sensitive=:sensitive AND c.pinned=1 AND c.deleted=0 LIMIT 1"
    )
    suspend fun folderOfOther(id: Int, text: String, sensitive: Boolean): String?

    @Query("INSERT OR REPLACE INTO $FILED (id, folder) VALUES (:id, :folder)")
    suspend fun file(id: Int, folder: String)

    @Query("DELETE FROM $FILED WHERE id=:id")
    suspend fun unfile(id: Int)

    /** Those no favourites any more, and of folders gone. */
    @Query("DELETE FROM $FILED WHERE id NOT IN (SELECT id FROM ${ClipboardEntry.TABLE_NAME} WHERE pinned=1) OR folder NOT IN (SELECT name FROM $FOLDERS)")
    suspend fun tidy()

    companion object {
        const val FOLDERS = "clip_folder"
        const val FILED = "clip_in_folder"

        internal val MADE_AT_OPEN = object : RoomDatabase.Callback() {
            override fun onOpen(db: SupportSQLiteDatabase) {
                db.execSQL("CREATE TABLE IF NOT EXISTS $FOLDERS (name TEXT PRIMARY KEY NOT NULL, place INTEGER NOT NULL, made INTEGER NOT NULL)")
                db.execSQL("CREATE TABLE IF NOT EXISTS $FILED (id INTEGER PRIMARY KEY NOT NULL, folder TEXT NOT NULL)")
            }
        }
    }
}
