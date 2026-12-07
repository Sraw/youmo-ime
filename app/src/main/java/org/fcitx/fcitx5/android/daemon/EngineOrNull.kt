/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.daemon

import kotlinx.coroutines.CancellationException
import org.fcitx.fcitx5.android.core.HostApi
import timber.log.Timber

/**
 * [block] on the host, null if it throws: the doors of the user's words and of the data throw with no engine (no
 * text pack, a library that did not load), where a page's scope has no handler and the throw would end the process.
 */
suspend fun <T> HostConnection.engineOrNull(tag: String, block: suspend HostApi.() -> T): T? = try {
    runOnReady(block)
} catch (e: CancellationException) {
    throw e
} catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
    Timber.w(e, "%s: no answer from the engine", tag)
    null
}
