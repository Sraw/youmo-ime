/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.content.Context
import androidx.annotation.StringRes
import androidx.core.os.UserManagerCompat
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.pack.PackStore
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.utils.appContext
import java.io.IOException

/**
 * Why a page of the user's words cannot be done now, read from what the app already knows (on the main thread, not
 * through the host): the phone locked, no engine, no text pack; null when none of these, the caller's own words then.
 */
@StringRes
fun engineMissing(ctx: Context): Int? = engineMissing(
    UserManagerCompat.isUserUnlocked(ctx),
    // the library not loading is known from the packs before any engine was tried: no "import the text pack" then
    EngineBridge.engineDown || PackStore.unloaded,
    PackStore.ready(PackKind.TEXT),
)

/** [engineMissing]'s words where a page's file is read by the library that did not load. */
class EngineNotLoaded(cause: LinkageError? = null) : IOException(appContext.getString(R.string.engine_unavailable_here), cause)

/** [block] reads a file by the engine library's rules; not loaded, the pages say so as for a file they cannot read. */
internal inline fun <T> withEngineLibrary(block: () -> T): T = try {
    block()
} catch (e: LinkageError) {
    throw EngineNotLoaded(e)
}

@StringRes
internal fun engineMissing(unlocked: Boolean, engineDown: Boolean, textPack: Boolean): Int? = when {
    !unlocked -> R.string.learning_not_now
    engineDown -> R.string.engine_unavailable_here
    !textPack -> R.string.engine_pack_first
    else -> null
}
