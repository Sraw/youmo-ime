/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.daemon

import kotlinx.coroutines.CoroutineScope
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.HostCached

interface HostConnection {

    /** Reads what the host keeps, on the caller's thread: what the main thread asks. */
    fun <T> cached(read: HostCached.() -> T): T

    /** Runs [block] on a background thread, the caller blocked till it is done: for work that must end first (a save as the phone shuts down). */
    fun <T> runImmediately(block: suspend HostApi.() -> T): T

    /** Runs [block] in the caller's thread, suspending until fcitx is ready. The usual choice. */
    suspend fun <T> runOnReady(block: suspend HostApi.() -> T): T

    /** Runs [block] in a thread pool if fcitx is ready, else does nothing; never blocks the caller. */
    fun runIfReady(block: suspend HostApi.() -> Unit)

    val lifecycleScope: CoroutineScope
}