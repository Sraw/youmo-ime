/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android

import android.os.ParcelFileDescriptor
import com.sun.jna.Library
import com.sun.jna.Native
import com.sun.jna.Platform
import org.robolectric.annotation.Implementation
import org.robolectric.annotation.Implements
import org.robolectric.shadows.ShadowParcelFileDescriptor
import org.robolectric.util.ReflectionHelpers
import java.io.IOException
import java.io.RandomAccessFile

/**
 * [ParcelFileDescriptor.detachFd] as on a device for a file opened by path: the descriptor the caller then owns.
 * Robolectric's keeps the file in a RandomAccessFile and its detachFd dies on the JVM (`FileDescriptor.getOwnerId$`),
 * which the Rust engine's file opener (RustEngineFiles) reaches for every pack file it maps.
 */
@Implements(ParcelFileDescriptor::class)
// extended, not replaced: open and the rest are Robolectric's
class DetachableFdShadow : ShadowParcelFileDescriptor() {

    @Implementation
    fun detachFd(): Int {
        // one made by dup(FileDescriptor) (an APK asset's) has no file of its own: an Error, as the engine's opener
        // turns an Exception into a quietly missing file
        ReflectionHelpers.getField<RandomAccessFile?>(this, "file")
            ?: throw AssertionError("detachFd of a descriptor not opened by path: not shadowed")
        // a copy of its own: the RandomAccessFile's is closed with it, as a detached one's owner is the caller alone
        val fd = libc.dup(fd)
        if (fd < 0) {
            val errno = Native.getLastError()
            close()
            throw IOException("dup failed: errno $errno")
        }
        close()
        return fd
    }

    private interface LibC : Library {
        fun dup(fd: Int): Int
    }

    private companion object {
        val libc: LibC = Native.load(Platform.C_LIBRARY_NAME, LibC::class.java)
    }
}
