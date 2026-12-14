/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.ParcelFileDescriptor
import org.fcitx.fcitx5.android.data.pack.AppData
import org.fcitx.fcitx5.android.data.pack.PackUnavailableException
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.utils.appContext
import java.io.File
import java.io.FileNotFoundException
import java.io.IOException
import java.util.concurrent.ConcurrentHashMap

/**
 * The files the Rust engine maps, opened as [AppData] maps them for Kotlin's: a pack's file, an APK asset where it lies,
 * an absolute path. The descriptor goes to the engine, which closes it.
 */
internal object RustEngineFiles {

    // the pack's own exception, put back as the cause of the engine's, so the keyboard names the missing pack
    private val unavailable = ConcurrentHashMap<String, PackUnavailableException>()

    fun open(path: String): Opened {
        if (path.startsWith("/")) return region(File(path))
        val kind = PackKind.of(path)
        if (kind != null) {
            val file = try {
                AppData.file(path)
            } catch (e: PackUnavailableException) {
                unavailable[e.kind.id] = e
                return Opened.Unavailable(e.kind.id, e.status.javaClass.simpleName)
            } catch (e: FileNotFoundException) {
                return Opened.Missing(e.message ?: path)
            }
            // usable again (imported, repaired): a later failure is not told the old reason
            unavailable.remove(kind.id)
            return region(file)
        }
        return try {
            appContext.assets.openFd(path).use { fd ->
                Opened.Region(ParcelFileDescriptor.dup(fd.fileDescriptor).detachFd(), fd.startOffset.toULong(), fd.length.toULong())
            }
        } catch (expected: FileNotFoundException) {
            // a compressed asset (OpenCC's tables) has no place to map: a copy of this build's, made once
            try {
                region(copied(path))
            } catch (c: IOException) {
                Opened.Missing("$path: ${c.message}")
            }
        }
    }

    fun unavailable(kind: String, status: String): IOException = IOException("the $kind pack is $status", unavailable[kind])

    private fun region(file: File): Opened {
        if (!file.isFile) return Opened.Missing("no $file")
        return Opened.Region(ParcelFileDescriptor.open(file, ParcelFileDescriptor.MODE_READ_ONLY).detachFd(), 0u, file.length().toULong())
    }

    // in the code cache, which an update of the app empties: never another build's asset
    private fun copied(path: String): File {
        val file = File(appContext.codeCacheDir, "rust-engine-assets/$path")
        if (file.isFile) return file
        file.parentFile?.mkdirs()
        // a name of its own: two threads asking at once must not write one file
        val tmp = File.createTempFile("${file.name}.", ".tmp", file.parentFile)
        return try {
            appContext.assets.open(path).use { input ->
                tmp.outputStream().use { out ->
                    input.copyTo(out)
                    // whole on disk before the name: only the name is checked after
                    out.fd.sync()
                }
            }
            if (!tmp.renameTo(file) && !file.isFile) throw IOException("cannot name $file")
            file
        } finally {
            tmp.delete()
        }
    }
}
