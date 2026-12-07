/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.FcitxApplication
import timber.log.Timber
import java.io.File

/**
 * What a P5 build left beside the user's data: the copy made before the switch to Rust (and its half-made and
 * half-replaced ones), the marker of which engine wrote last, and a restore from the copy killed half way. Nothing
 * writes them now; `files/engine` and `engine.old` (an import's) are not theirs.
 */
object EngineLeftovers {

    internal val NAMES = listOf("engine-before-rust", "engine-before-rust.tmp", "engine-before-rust.old", "engine-writer", "engine.tmp")

    /**
     * Deletes them from [files]; each start, as a copy is as big as the user's data: off the host's thread. Not in
     * [directBoot]: the credential-encrypted files are not there yet.
     */
    fun drop(files: File, directBoot: Boolean = FcitxApplication.getInstance().isDirectBootMode) {
        if (directBoot) return
        for (name in NAMES) {
            val f = File(files, name)
            if (f.exists() && !f.deleteRecursively()) Timber.w("%s not deleted", f)
        }
    }
}
