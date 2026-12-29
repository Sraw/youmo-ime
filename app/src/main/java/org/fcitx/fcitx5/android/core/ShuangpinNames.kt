/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.content.Context
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.engine.rs.RustSchemes
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import java.io.File

/** 双拼's schemes as the pages show them, the user's own by the names of their files. */
object ShuangpinNames {

    private val NAMES = mapOf(
        EngineSettings.ZIRANMA to R.string.shuangpin_ziranma,
        EngineSettings.MS to R.string.shuangpin_ms,
        EngineSettings.XIAOHE to R.string.shuangpin_xiaohe,
        EngineSettings.SHOUDAO to R.string.shuangpin_shoudao,
        EngineSettings.LUAN17 to R.string.shuangpin_luan17,
    )

    /** `EngineBridge.userDir`: where the keyboard's engine reads the user's schemes. */
    fun dir(context: Context) = File(context.filesDir, "engine")

    /** Null for one never here; a deleted one's says so. */
    fun of(context: Context, key: String): String? =
        NAMES[key]?.let(context::getString) ?: RustSchemes.nameOf(dir(context), key).ifEmpty { null }

    /** What is typed with where the setting says [stored] (null: none). */
    fun inUse(context: Context, stored: String?): RustSchemes.InUse = RustSchemes.inUse(dir(context), stored ?: EngineSettings.XIAOHE)

    /** 双拼方案's choices, the app's own then the user's, those that do not read left out. */
    fun offered(context: Context, stored: String): List<String> = RustSchemes.rows(dir(context), stored).filter { it.reads }.map { it.stored }
}
