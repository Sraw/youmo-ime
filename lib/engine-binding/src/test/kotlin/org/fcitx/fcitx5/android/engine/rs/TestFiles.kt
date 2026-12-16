/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import com.sun.jna.Library
import com.sun.jna.Native
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.platform.Clock
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import java.io.File

/** The made-up data the Rust engine's own tests type on, opened as the app opens a pack's files. */
class TestFiles(private val parity: File = File(System.getProperty("parity.dir") ?: "../engine-rs/parity")) {
    fun open(path: String): Opened {
        val file = if (path == InputMethodCatalog.PINYIN_DATA) File(parity, "fixture.data") else File(parity, "engine/files/$path")
        val fd = if (file.isFile) libc.open(file.path, 0) else -1
        return if (fd < 0) Opened.Missing("no $path") else Opened.Region(fd, 0u, file.length().toULong())
    }

    private interface LibC : Library {
        fun open(path: String, flags: Int): Int
    }

    private companion object {
        val libc: LibC by lazy { Native.load("c", LibC::class.java) }
    }
}

/** A clock that moves only when told. */
class TestClock : Clock {
    @Volatile
    private var up = 0L

    override fun uptimeMillis() = up

    override fun now() = EPOCH + up

    override fun offset(at: Long) = 0

    fun advance(millis: Long) {
        up += millis
    }

    private companion object {
        /** The wall clock at uptime 0. */
        const val EPOCH = 1_765_000_000_000L
    }
}
