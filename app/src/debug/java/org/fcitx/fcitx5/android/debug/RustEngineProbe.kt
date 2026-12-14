/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.debug

import android.content.ContentProvider
import android.content.ContentValues
import android.database.Cursor
import android.net.Uri
import android.os.Binder
import android.os.Bundle
import android.os.SystemClock
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.EngineBridge
import org.fcitx.fcitx5.android.core.RustEngineSetup
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustScenes
import org.fcitx.fcitx5.android.engine.rs.ffi.slowEngineWrites

/**
 * The Rust engine's probe for the shell, in debug and benchmark builds (DUMP, shell or root only), which UAT and the
 * phone's runs use:
 *
 *     adb shell content call --uri content://<package>.rust.engine --method get
 *     adb shell content call --uri content://<package>.rust.engine --method slow --arg <ms>
 *
 * Both answer the panics counted so far (`panics`), why the engine made last is none (`failed`, or none), the host
 * restarts spent on engines that broke opening (`remakes`), and of the engine made last its `kernel`, `busy`,
 * `mapped` and all its panics, its own threads' too (`enginePanics`), and the engine calls its host's keys failed
 * (`hostFailures`: call and input method = count, `none`, or `?` with no host or none answered in time).
 */
class RustEngineProbe : ContentProvider() {

    override fun onCreate(): Boolean = true

    private fun shellOnly() {
        val uid = Binder.getCallingUid() % PER_USER
        if (uid != SHELL_UID && uid != ROOT_UID) throw SecurityException("the shell's only, not uid $uid")
    }

    // a process started for this call: the binder thread may run before Application.onCreate has finished
    private fun appCreated() {
        val until = SystemClock.uptimeMillis() + APP_WAIT_MS
        while (runCatching { FcitxApplication.getInstance() }.isFailure) {
            check(SystemClock.uptimeMillis() < until) { "the app was not created in $APP_WAIT_MS ms" }
            Thread.sleep(POLL_MS)
        }
    }

    override fun call(method: String, arg: String?, extras: Bundle?): Bundle {
        shellOnly()
        appCreated()
        val out = Bundle()
        when (method) {
            "get" -> Unit
            "slow" -> slowWrites(requireNotNull(arg?.toLongOrNull()) { "--arg <ms>, not $arg" })
            else -> throw IllegalArgumentException("method: get or slow, not $method")
        }
        told(out)
        return out
    }

    override fun query(uri: Uri, projection: Array<out String>?, selection: String?, selectionArgs: Array<out String>?, sortOrder: String?): Cursor? = null
    override fun getType(uri: Uri): String? = null
    override fun insert(uri: Uri, values: ContentValues?): Uri? = null
    override fun delete(uri: Uri, selection: String?, selectionArgs: Array<out String>?) = 0
    override fun update(uri: Uri, values: ContentValues?, selection: String?, selectionArgs: Array<out String>?) = 0

    companion object {
        private const val PER_USER = 100_000
        private const val SHELL_UID = 2000
        private const val ROOT_UID = 0
        private const val APP_WAIT_MS = 10_000L
        private const val POLL_MS = 50L
        private const val MAPPED_WAIT_MS = 5_000L

        internal fun failures(counts: Map<String, Long>) = counts.entries.sortedBy { it.key }.joinToString(",") { "${it.key}=${it.value}" }.ifEmpty { "none" }

        /** What [call] answers whatever the method. */
        internal fun told(out: Bundle) {
            out.putInt("panics", AppPrefs.getInstance().internal.rustEnginePanics.getValue())
            out.putString("failed", EngineBridge.loadFailed?.toString() ?: "none")
            out.putInt("remakes", RustEngineSetup.remakes)
            out.putInt("scenePanics", RustScenes.panics)
            val e = RustEngineSetup.current ?: return
            out.putString("kernel", e.kernel)
            out.putLong("busy", e.busy)
            out.putInt("enginePanics", e.panics)
            // G12: answered on the engine's thread after the keys queued; "?" if it is gone or busy past the wait
            out.putString("mapped", e.mappedFrom(MAPPED_WAIT_MS)?.joinToString(",") ?: "?")
            // the engine calls the host's keys failed (a key answered by nothing), by call and input method
            out.putString("hostFailures", e.hostFailuresFrom(MAPPED_WAIT_MS)?.let(::failures) ?: "?")
        }

        /**
         * G8's and LC-38's seam: the engine's writes of the user's data (compactions, backups) wait [ms] before they
         * start, so a host restart lands while one is still to do; 0 for none. This process only.
         */
        fun slowWrites(ms: Long) {
            require(ms >= 0) { "--arg <ms> not below 0, not $ms" }
            slowEngineWrites(ms.toULong())
        }
    }
}
