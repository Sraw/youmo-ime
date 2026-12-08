/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 */
package org.fcitx.fcitx5.android.data

import android.database.sqlite.SQLiteDatabase
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.backup.RestorePlan
import org.fcitx.fcitx5.android.data.clipboard.CLIPBOARD_DATABASE
import org.fcitx.fcitx5.android.data.clipboard.db.ClipboardEntry
import org.fcitx.fcitx5.android.engine.learn.backup.RestoreStash
import org.fcitx.fcitx5.android.utils.withTempDir
import java.io.File
import java.io.OutputStream
import java.util.zip.ZipEntry
import java.util.zip.ZipOutputStream

/** 备份全部 as 0.7.1 wrote it, which phones still restore: what a `.youmobackup` is made of, and the clipboard. */
internal fun oldBackup(dest: OutputStream, dirs: UserDataManager.Dirs, learning: ByteArray? = null) = ZipOutputStream(dest).use { zip ->
    for ((name, file) in PortableBackup.picked(dirs, learning != null)) {
        zip.putNextEntry(ZipEntry(name))
        if (!name.endsWith("/")) zip.write(file.readBytes())
    }
    withTempDir { dir ->
        clipboardWithoutSensitive(dirs.dataBases, dir)?.let {
            zip.putNextEntry(ZipEntry("databases/${it.name}"))
            zip.write(it.readBytes())
        }
    }
    learning?.let {
        zip.putNextEntry(ZipEntry(RestoreStash.BACKUP))
        zip.write(it)
    }
    zip.putNextEntry(ZipEntry("metadata.json"))
    zip.write("""{"packageName":"${BuildConfig.APPLICATION_ID}","versionCode":${BuildConfig.VERSION_CODE},"versionName":"1","exportTime":0}""".encodeToByteArray())
}

private fun clipboardWithoutSensitive(databases: File, dir: File): File? {
    (listOf("") + RestorePlan.JOURNALS).map { File(databases, CLIPBOARD_DATABASE + it) }.filter { it.isFile }.forEach { it.copyTo(File(dir, it.name)) }
    val copy = File(dir, CLIPBOARD_DATABASE).takeIf { it.isFile } ?: return null
    SQLiteDatabase.openDatabase(copy.path, null, SQLiteDatabase.OPEN_READWRITE).use { db ->
        db.disableWriteAheadLogging()
        db.execSQL("DELETE FROM ${ClipboardEntry.TABLE_NAME} WHERE sensitive=1")
        db.execSQL("VACUUM")
    }
    return copy
}
