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
import android.text.TextPaint
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.EngineBeforeRust
import org.fcitx.fcitx5.android.core.EngineBridge
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.pinyin.MergedDictionary
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.runtime.EngineChoice
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.input.address.AddressStore
import org.fcitx.fcitx5.android.input.popup.EmojiModifier
import org.fcitx.fcitx5.android.utils.Const
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.File
import java.io.IOException
import java.util.concurrent.atomic.AtomicInteger
import kotlin.concurrent.thread

/**
 * The Rust engine in a debug or benchmark build made with it: registered as [EngineBridge.choice]'s when the app's
 * process starts (a provider is made before the application), switched by the developer page or the shell, which
 * UAT and the phone's runs use (DUMP, shell or root only):
 *
 *     adb shell content call --uri content://<package>.rust.engine --method set --arg on|off
 *     adb shell content call --uri content://<package>.rust.engine --method get
 *
 * Both answer the switch (`pref`), the engine made last (`inUse`: KOTLIN, RUST, or none yet), a switch waiting for
 * the process to restart (`kept`), why Rust's was not made (`failed`), the panics thrown at its doors so far
 * (`panics`), and of the Rust engine made last its `kernel`, `busy` and all its panics, its own threads' too
 * (`enginePanics`); `set` also whether the instance `restarted` (false while it was still starting: then the engine
 * is not yet the one asked).
 */
class RustEngineSwitch : ContentProvider() {

    override fun onCreate(): Boolean {
        register(EngineBridge.choice)
        return true
    }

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
            "set" -> {
                val on = when (arg) {
                    "on" -> true
                    "off" -> false
                    else -> throw IllegalArgumentException("--arg on or off, not $arg")
                }
                out.putBoolean("restarted", switch(on))
            }
            "get" -> Unit
            else -> throw IllegalArgumentException("method: set or get, not $method")
        }
        val choice = EngineBridge.choice
        out.putBoolean("pref", AppPrefs.getInstance().internal.rustEngine.getValue())
        out.putString("inUse", choice.inUse?.name ?: "none")
        out.putString("kept", choice.kept?.name ?: "none")
        out.putString("failed", choice.rustFailed?.toString() ?: "none")
        out.putInt("panics", AppPrefs.getInstance().internal.rustEnginePanics.getValue())
        current?.let { e ->
            out.putString("kernel", e.kernel)
            out.putLong("busy", e.busy)
            out.putInt("enginePanics", e.panics)
        }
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

        // past this many panics at one engine's doors it goes back to Kotlin's, as a restart does
        private const val PANICS_TILL_KOTLIN = 3

        /** The Rust engine made last; its counts read on any thread. */
        @Volatile
        var current: RustEngines? = null
            private set

        private val panics = AtomicInteger()

        /** Sets the switch and restarts the instance, whose next engine is the one asked; blocks, off the main thread. */
        fun switch(on: Boolean): Boolean {
            AppPrefs.getInstance().internal.rustEngine.setValue(on)
            return HostDaemon.restartFcitx()
        }

        fun register(choice: EngineChoice<EngineBridge>) {
            choice.rust = ::make
            choice.rustWanted = { AppPrefs.getInstance().internal.rustEngine.getValue() }
            choice.onRustFailed = { Timber.e(it, "the Rust engine was not made: Kotlin's types") }
            // Rust's told in make, before it opens them
            choice.onMade = { bridge, kind -> if (kind == EngineChoice.Kind.KOTLIN) bridge.userDir()?.parentFile?.let { wrote(it, kind) } }
        }

        /** Made where Kotlin's would be, on the host's thread, after the engine before has closed with its writes done. */
        internal fun make(bridge: EngineBridge, choice: EngineChoice<EngineBridge> = EngineBridge.choice): EngineDoors {
            val userDir = bridge.userDir()?.let(bridge::restored)
            userDir?.parentFile?.let { files ->
                if (copies(choice, files)) copy(files)
                // before it opens them: one that ends the process at its start is still known to have written
                wrote(files, EngineChoice.Kind.RUST)
            }
            panics.set(0)
            return RustEngines(parts(bridge, userDir)).also { current = it }
        }

        /**
         * What Kotlin's engine wrote last, so what a restore puts back, whichever process it was in; never while a
         * close timed out (its writes half done). Not told (a build before the marker): only if there is no copy.
         */
        internal fun copies(choice: EngineChoice<*>, files: File) = choice.kept == null &&
            when (EngineBeforeRust.wroteLast(files)) {
                EngineChoice.Kind.RUST -> false
                EngineChoice.Kind.KOTLIN -> true
                null -> !EngineBeforeRust.copyOf(files).exists()
            }

        private fun wrote(files: File, kind: EngineChoice.Kind) = try {
            EngineBeforeRust.wrote(files, kind)
        } catch (e: IOException) {
            Timber.e(e, "which engine wrote the user's data last not kept")
        }

        private fun copy(files: File) = try {
            EngineBeforeRust.copy(files)
        } catch (e: IOException) {
            Timber.e(e, "the engine's data not copied before the switch to Rust")
        }

        private fun parts(bridge: EngineBridge, userDir: File?) = RustEngines.Parts(
            open = RustEngineFiles::open,
            userDir = userDir,
            onError = bridge::userDataFailed,
            additions = { bridge.additionsIn().let { (a, dir) -> RustEngines.Added(a, File(dir, MergedDictionary.FILE), dir) } },
            emojiShows = EmojiModifier.validator(),
            // a paint of its own: this is the fcitx thread's
            textShows = TextPaint().let { paint -> paint::hasGlyph },
            simplifier = true,
            installFile = File(appContext.noBackupFilesDir, "learn.install"),
            appVersion = Const.versionName,
            legacyFiles = bridge.legacyFiles(),
            addresses = AddressStore::data,
            putAddresses = AddressStore::put,
            unkept = bridge::learningUnkept,
            between = bridge.between,
            log = { level, message -> Timber.log(LOG_PRIORITIES.getOrElse(level) { android.util.Log.ERROR }, "rust: %s", message) },
            packUnavailable = RustEngineFiles::unavailable,
            panicked = ::panicked,
        )

        private fun panicked(engines: Int) {
            val internal = AppPrefs.getInstance().internal
            internal.rustEnginePanics.setValue(internal.rustEnginePanics.getValue() + 1)
            Timber.e("the Rust engine panicked (%d in this engine)", engines)
            if (panics.incrementAndGet() == PANICS_TILL_KOTLIN) {
                // the restart waits for this thread's queue: from another
                thread(name = "rust-engine-off") { switch(false) }
            }
        }

        private val LOG_PRIORITIES = listOf(android.util.Log.DEBUG, android.util.Log.INFO, android.util.Log.WARN, android.util.Log.ERROR)
    }
}
