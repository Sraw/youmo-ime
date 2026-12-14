/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.auxCodeImport
import org.fcitx.fcitx5.android.engine.rs.ffi.auxCodeImported
import java.io.File

/** 辅助码's imported table, read and written by the engine's own rules into the directory it reads it from. */
object RustAuxCode {
    /** [failure]: `too_large`, `not_text`, `empty` or `write`, the last table kept; null where [chars] were kept. */
    data class Imported(val failure: String?, val chars: Int, val codes: Int, val skipped: Int)

    fun import(userDir: File, bytes: ByteArray): Imported = auxCodeImport(userDir.path, bytes).let {
        Imported(it.failure, it.chars.toInt(), it.codes.toInt(), it.skipped.toInt())
    }

    /** 0 for none imported. */
    fun imported(userDir: File): Int = auxCodeImported(userDir.path).toInt()
}
