/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.auxCodeImport
import org.fcitx.fcitx5.android.engine.rs.ffi.auxCodeImported
import org.fcitx.fcitx5.android.engine.rs.ffi.auxCodesLacking
import java.io.File

/** 辅助码's imported table, read and written by the engine's own rules into the directory it reads it from. */
object RustAuxCode {
    /** [failure]: `too_large`, `too_many`, `not_text`, `empty` or `write`, the last table kept; null where [chars] were kept. */
    data class Imported(val failure: String?, val chars: Int, val codes: Int, val skipped: Int)

    /** A table there: its characters, 0 for none, and whether 乱序17 types it (its letters stand for initials). */
    data class Kept(val chars: Int, val onLuan17: Boolean)

    /** The schemes (`EngineSettings.AUX_CODES`' names) whose table is none of a text pack's [paths]: all but 自然码 before v5. */
    fun lacking(paths: List<String>): List<String> = auxCodesLacking(paths)

    fun import(userDir: File, bytes: ByteArray): Imported = auxCodeImport(userDir.path, bytes).let {
        Imported(it.failure, it.chars.toInt(), it.codes.toInt(), it.skipped.toInt())
    }

    fun imported(userDir: File): Kept = auxCodeImported(userDir.path).let { Kept(it.chars.toInt(), it.onLuan17) }
}
