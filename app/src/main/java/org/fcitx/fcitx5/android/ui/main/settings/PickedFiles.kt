/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.provider.DocumentsContract
import android.provider.OpenableColumns
import android.system.Os
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.ui.main.MainActivity
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.toast
import timber.log.Timber
import java.io.DataInputStream
import java.io.File
import java.io.IOException
import java.io.InputStream
import java.io.OutputStream

/** An IOException instead of null for no stream, and for what [MainActivity.importable] refuses (app-private `file:` paths). */
internal fun ContentResolver.openInputStreamOrThrow(uri: Uri): InputStream =
    openInputStream(checked(uri)) ?: throw IOException("cannot read $uri")

/** As above, to write it from empty: from Android 10 mode `w` leaves the rest of a longer file that is replaced, so `wt`, or for a provider without it the file cut by hand. */
internal fun ContentResolver.openOutputStreamOrThrow(uri: Uri): OutputStream {
    val to = checked(uri)
    val emptied = try {
        openOutputStream(to, "wt")
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        // whichever a provider throws for a mode it does not know; what else is wrong is thrown again by the next open
        Timber.i("not opened as wt: %s", e.javaClass.name)
        null
    }
    return emptied ?: (openAssetFileDescriptor(to, "w") ?: throw IOException("cannot write $uri")).let { file ->
        // a pipe has nothing to cut
        runCatching { Os.ftruncate(file.fileDescriptor, 0) }
        // the stream owns it once made; not made, the provider's fd is closed here, not at a GC
        runCatching { file.createOutputStream() }.onFailure { file.close() }.getOrThrow()
    }
}

/** A picked file being written from a copy of the app's. */
internal class PickedSave(private val files: ContentResolver, private val uri: Uri) {
    // whether the save page made the file, as it was before the first open; null: not asked
    private var made: Boolean? = null
    private var opened = false
    private var whole = false

    /** Once [written]: whether the file read as the copy. */
    var checked = false
        private set

    fun open(): OutputStream {
        if (made == null) made = files.isEmpty(uri)
        return files.openOutputStreamOrThrow(uri).also { opened = true }
    }

    /** [copy] was written and closed, nothing thrown: from here the file stays, whatever its provider says of it. */
    fun written(copy: File, lateMs: Long = LATE_MS) {
        whole = true
        checked = files.holds(uri, copy, lateMs)
    }

    /**
     * The document the save page made deleted. One the user was to replace stays: a provider that writes elsewhere first still has
     * it whole. Whether a file that may be damaged is left.
     */
    fun failed(): Boolean {
        if (whole) return false
        if (!(made ?: files.isEmpty(uri))) return opened
        return !runCatching { DocumentsContract.deleteDocument(files, uri) }
            .onFailure { Timber.w("a failed export left: %s", it.javaClass.name) }.getOrDefault(false)
    }

    private companion object {
        const val LATE_MS = 1000L
    }
}

/**
 * What [make] writes, copied to [uri] once whole: a [make] that fails touches no file the user was to replace. A copy cut
 * short is deleted, or said to be left where a file was there before.
 */
internal suspend fun Context.exportTo(uri: Uri, make: (OutputStream) -> Unit) = withContext(Dispatchers.IO) {
    val save = PickedSave(contentResolver, uri)
    val copy = File.createTempFile("export", null, cacheDir)
    try {
        copy.outputStream().use(make)
        copy.inputStream().use { from -> save.open().use { from.copyTo(it) } }
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        throw if (save.failed()) IOException(getString(R.string.export_left_damaged), e) else e
    } finally {
        copy.delete()
    }
}

// a cloud's or a share's provider may say the old length, or none, for a while after the close
private fun ContentResolver.holds(uri: Uri, copy: File, lateMs: Long): Boolean {
    repeat(3) {
        if (it > 0) Thread.sleep(lateMs)
        val size = runCatching { openFileDescriptor(checked(uri), "r")?.use { file -> file.statSize } }.getOrNull()
        if (size == copy.length() || runCatching { openInputStreamOrThrow(uri).use { now -> same(now, copy) } }.getOrDefault(false)) return true
    }
    return false
}

private fun same(now: InputStream, copy: File): Boolean = DataInputStream(copy.inputStream()).use { want ->
    val (got, wanted) = ByteArray(1 shl 16) to ByteArray(1 shl 16)
    while (true) {
        val n = now.read(got)
        if (n < 0) break
        // throws past the copy's end
        want.readFully(wanted, 0, n)
        for (i in 0 until n) if (got[i] != wanted[i]) return false
    }
    want.read() < 0
}

// listed as 0 and read as empty: a size may be late, or none offline, where the read of an old file may just end too
private fun ContentResolver.isEmpty(uri: Uri): Boolean {
    val size = runCatching {
        query(checked(uri), arrayOf(OpenableColumns.SIZE), null, null, null)?.use { if (it.moveToFirst() && !it.isNull(0)) it.getLong(0) else null }
    }.getOrNull()
    return size == 0L && runCatching { openInputStreamOrThrow(uri).use { it.read() < 0 } }.getOrDefault(false)
}

// pickers give content:; a file: comes from another app's ACTION_VIEW (old file managers)
private fun checked(uri: Uri): Uri = uri.takeIf { MainActivity.importable(appContext, it) } ?: throw IOException("not opened: ${uri.scheme}")

/** Logged and shown, not thrown: an IOException, or the SecurityException of a provider refusing a picked file. */
internal inline fun Context.showingFileErrors(what: String, block: () -> Unit) {
    try {
        block()
    } catch (e: IOException) {
        Timber.w(e, what)
        toast(e)
    } catch (e: SecurityException) {
        Timber.w(e, what)
        toast(e)
    }
}
