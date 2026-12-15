/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.os.Build
import android.text.TextPaint
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.data.pinyin.MergedDictionary
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.device.SdotTrial
import org.fcitx.fcitx5.android.engine.rs.RustEngines
import org.fcitx.fcitx5.android.engine.rs.preloadRustEngine
import org.fcitx.fcitx5.android.engine.runtime.EngineDoors
import org.fcitx.fcitx5.android.engine.runtime.RustPanics
import org.fcitx.fcitx5.android.input.address.AddressStore
import org.fcitx.fcitx5.android.input.popup.EmojiModifier
import org.fcitx.fcitx5.android.utils.Const
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber
import java.io.File
import kotlin.concurrent.thread

/**
 * The Rust engine, the only one the app runs ([EngineBridge.engineMaker]): made on the host's thread, its library
 * loaded ahead as the application starts. One that broke opening is remade by a host restart, [REMAKES] times a process.
 */
object RustEngineSetup {

    /** Loads the library off the main thread while the host starts, after a P5 build's leftovers are deleted. */
    fun install() {
        // JVM tests: an engine's JNI doors are the library's JNA loads, whose natives bind in one sandbox alone ([jni])
        if (Build.FINGERPRINT == ROBOLECTRIC) return
        thread(name = "engine-preload") {
            EngineLeftovers.drop(appContext.filesDir)
            runCatching { preloadRustEngine() }.onFailure { Timber.w(it, "the Rust engine's library not preloaded") }
        }
    }

    private const val ROBOLECTRIC = "robolectric"

    /** Pushes through plain JNI (the app's), not JNA (Robolectric's: plain JNI there binds a copy of the library a sandbox, not JNA's). */
    internal val jni = Build.FINGERPRINT != ROBOLECTRIC

    init {
        // the about page's kernel: the one the engine runs
        ThisDevice.rustKernel = { current?.kernel }
    }

    /** Host restarts a process spends on engines that broke opening; past them it has none. */
    const val REMAKES = 2

    /** The Rust engine made last; its counts read on any thread. */
    @Volatile
    var current: RustEngines? = null
        private set

    private fun newPanics() = RustPanics(::count)

    private fun count(n: Int) = AppPrefs.getInstance().internal.rustEnginePanics.let { it.setValue(it.getValue() + n) }

    /** A panic in the field's code (`RustEditing`), which no engine counts. */
    fun countPanic() = count(1)

    @Volatile
    private var panics = newPanics()

    /** A test's count of panics afresh, and no engine made last (the about page's kernel is the JVM's again). */
    @VisibleForTesting
    internal fun countPanicsAfresh() {
        panics = newPanics()
        current = null
    }

    // the engine before's panics on its own threads since its last door's: counted before the next engine's start
    private fun countPanicsBefore() {
        current?.let { panics.seen(enginePanics(it)) }
    }

    /** A test's engine: one that throws, as one whose library does not load. */
    @VisibleForTesting
    internal var newEngine: (RustEngines.Parts) -> RustEngines = ::RustEngines

    /** A test's panics of an engine. */
    @VisibleForTesting
    internal var enginePanics: (RustEngines) -> Int = { it.panics }

    /** Made on the host's thread, after the engine before has closed with its writes done ([EngineBridge.slot]). */
    fun make(bridge: EngineBridge): EngineDoors {
        val userDir = bridge.userDir()?.let(bridge::restored)
        countPanicsBefore()
        // counted once: a make that throws leaves none to count again
        current = null
        panics.made()
        return newEngine(parts(bridge, userDir)).also { current = it }
    }

    /** Restarts spent on broken engines this process, queued ones included. */
    @Volatile
    var remakes = 0
        private set

    // the broken engine a restart is queued for: each queued once
    private var remakeFor: EngineDoors? = null

    /** A test's restart: blocks till done, as [HostDaemon.restartFcitx]. */
    @VisibleForTesting
    internal var restart: () -> Unit = { HostDaemon.restartFcitx() }

    /** A test's count of [remakes] afresh. */
    @VisibleForTesting
    @Synchronized
    internal fun remakesAfresh() {
        remakes = 0
        remakeFor = null
    }

    /**
     * Queues a host restart for [broken] (on the host's thread, which the restart waits for: from another), whose
     * close and start make the next engine with the settings pushed again. False once [REMAKES] are spent.
     */
    @Synchronized
    fun remake(broken: EngineDoors): Boolean {
        if (remakeFor === broken) return true
        if (remakes >= REMAKES) return false
        remakes++
        remakeFor = broken
        Timber.e("the Rust engine broke opening: restart %d/%d", remakes, REMAKES)
        thread(name = "engine-remake") {
            // a host still starting is not restarted (false); one restarted but slow to start is (false too): counted
            val before = HostDaemon.restarts.value
            restart()
            if (HostDaemon.restarts.value == before) unqueued(broken)
        }
        return true
    }

    @Synchronized
    private fun unqueued(broken: EngineDoors) {
        remakes--
        if (remakeFor === broken) remakeFor = null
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
        // JNA's boundary costs 0.3–0.5 ms a call on a phone: the doors of every key through plain JNI. Not in JVM tests:
        // its natives bind in one class loader a JVM, and Robolectric has one a sandbox
        jni = jni,
        pin = ThisDevice.kernel.pin,
        // as Kotlin's engine picks it (a trial passed where the CPU does not report SDOT)
        kernel = ThisDevice.rustKernelWanted,
        kernelTested = ThisDevice.profile?.trial == SdotTrial.PASSED,
    )

    private fun panicked(engines: Int) {
        Timber.e("the Rust engine panicked (%d in this engine)", engines)
        panics.seen(engines)
    }

    private val LOG_PRIORITIES = listOf(android.util.Log.DEBUG, android.util.Log.INFO, android.util.Log.WARN, android.util.Log.ERROR)
}
