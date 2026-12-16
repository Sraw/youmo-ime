/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.content.ContentResolver
import android.content.Context
import android.net.Uri
import android.os.BatteryManager
import android.os.Process
import android.os.SystemClock
import android.util.Base64
import androidx.annotation.VisibleForTesting
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.withContext
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.rs.RustPackShelf
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackManifest
import org.fcitx.fcitx5.android.pack.PackRequirement
import org.fcitx.fcitx5.android.pack.Shelf
import org.fcitx.fcitx5.android.pack.PackStatus
import org.fcitx.fcitx5.android.pack.Refusal
import org.fcitx.fcitx5.android.pack.Replacing
import org.fcitx.fcitx5.android.pack.VerifyDue
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.causes
import timber.log.Timber
import java.io.File
import java.io.IOException
import java.io.InputStream
import kotlin.concurrent.thread

/** In device-protected `files/packs` (read before first unlock, kept across upgrades). */
object PackStore {

    class State(val statuses: Map<PackKind, PackStatus>, val generation: Int) {
        fun status(kind: PackKind): PackStatus = statuses.getValue(kind)

        fun ready(kind: PackKind) = status(kind) is PackStatus.Ready
    }

    private val root: File
        get() = File(appContext.createDeviceProtectedStorageContext().filesDir, "packs")

    // loaded when first asked (FcitxApplication asks off the main thread at start)
    @Volatile
    private var opened: Shelf? = null

    private val shelf: Shelf
        get() = opened ?: synchronized(this) {
            opened ?: openShelf { RustPackShelf(root, trustedKeys(), requirements(), support = DeviceEngineSupport.of(appContext)) }.also {
                opened = it
                // not after an import: it would delete the generation the old host may read till [changed] restarts it
                if (it !is UnloadedShelf) thread(name = "packs-tidy") { tidyAtStart(it) }
            }
        }

    /**
     * The shelf [make] gives, loaded; where the engine library does not load (or the load fails) one with no packs
     * that refuses imports ([unloaded]), so the keyboard says the engine failed (EngineBridge) instead of crashing on every read.
     */
    @VisibleForTesting
    internal fun openShelf(make: () -> Shelf): Shelf = try {
        // leftovers deleted afterwards on their own thread, so a main-thread wait is the load alone
        make().also {
            it.load(tidy = false)
            Timber.i("packs: %s", summary(it::status))
        }
    } catch (e: LinkageError) {
        UnloadedShelf(e)
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        // a panic in the load is uniffi's InternalException, a kotlin.Exception
        UnloadedShelf(e)
    }

    /** The engine library did not load: no pack can be read, and the keyboard says the engine failed (no import gate). */
    val unloaded: Boolean
        get() = shelf is UnloadedShelf

    // an import begun since the start: the start's tidy waits for the next start
    @Volatile
    private var imported = false

    @VisibleForTesting
    internal fun tidyAtStart(shelf: Shelf, begun: () -> Boolean = { imported }) = synchronized(shelf) { if (!begun()) leftovers("tidy", shelf::tidy) }

    // leftovers kept till the next start, said, rather than a panic (uniffi's InternalException) ending the app:
    // tidy runs on its own thread
    private fun leftovers(what: String, clear: () -> Unit) = try {
        clear()
    } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
        Timber.w(e, "packs: %s failed, leftovers kept", what)
    }

    private val mutableState by lazy { MutableStateFlow(State(snapshot(), 0)) }

    val state: StateFlow<State>
        get() = mutableState.asStateFlow()

    private val importing = Mutex()

    fun status(kind: PackKind): PackStatus = shelf.status(kind)

    fun ready(kind: PackKind) = status(kind) is PackStatus.Ready

    fun dir(kind: PackKind): File? = shelf.dir(kind)

    /** Whether the text pack has 五笔 98's tables (v2 on): by its file list, not its version. */
    fun hasWubi98(): Boolean =
        (status(PackKind.TEXT) as? PackStatus.Ready)?.manifest?.files?.let { files -> InputMethodCatalog.hasWubi98(files.map { it.path }) } == true

    fun warmUp() {
        mutableState.value
    }

    // the lock waits out the start's load on its own thread, which would otherwise put the app's shelf back over this one
    @VisibleForTesting
    fun useShelf(shelf: Shelf) {
        synchronized(this) { opened = shelf }
        mutableState.value = State(snapshot(), mutableState.value.generation + 1)
    }

    /** Off in JVM tests: a thread reading packs 30 s after a test's start would land in another. */
    @VisibleForTesting
    var verifiesInBackground = System.getProperty("youmo.packs.verify") != "off"

    /** The 30-day read (hundreds of MB) waits for charging; the post-import one does not. */
    fun verifyInBackground() {
        if (!verifiesInBackground) return
        thread(name = "packs-verify", priority = Thread.MIN_PRIORITY, isDaemon = true) {
            Thread.sleep(VERIFY_AFTER_MS)
            while (true) {
                val waiting = runCatching { verifyDue(::charging) }
                    .onFailure { Timber.e(it, "resource packs not verified") }.getOrDefault(false)
                if (!waiting) break
                Thread.sleep(CHARGING_POLL_MS)
            }
        }
    }

    /** True if one is left waiting for the charger. */
    @VisibleForTesting
    fun verifyDue(charging: () -> Boolean): Boolean {
        var waiting = false
        val damaged = PackKind.entries.filter { kind ->
            when (shelf.due(kind)) {
                VerifyDue.NONE -> false
                VerifyDue.UNVERIFIED -> shelf.verify(kind)
                VerifyDue.STALE -> if (charging()) shelf.verify(kind) else false.also { waiting = true }
            }
        }
        damaged(damaged)
        return waiting
    }

    @VisibleForTesting
    fun verifyNow(): Boolean {
        return damaged(PackKind.entries.filter { shelf.verify(it) })
    }

    private fun damaged(kinds: List<PackKind>): Boolean {
        if (kinds.isEmpty()) return false
        Timber.w("resource packs damaged: %s", kinds.joinToString { it.id })
        changed(kinds)
        return true
    }

    // per process: a non-pack engine failure (a bug) does not cost a read of hundreds of MB each time
    private val readAfterFailure = HashSet<File>()

    /**
     * A pack damaged since its last read becomes [PackStatus.Damaged] (the gate) rather than an engine failing at each
     * start. Limited so a crash loop does not read hundreds of MB each time; restarted off the host's thread (it waits).
     */
    fun verifyAfterFailure(kind: PackKind, e: Throwable): Boolean {
        if (e.causes().any { it is PackUnavailableException }) return false
        val gen = shelf.dir(kind) ?: return false
        val verifiedAt = shelf.verifiedAt(kind)
        val now = System.currentTimeMillis()
        if (verifiedAt != null && (now - verifiedAt in 0..RECENTLY_MS || verifiedAt in processStartedAt()..now)) {
            Timber.i("resource pack %s read through lately: not again after the host failed", kind.id)
            return false
        }
        if (!synchronized(readAfterFailure) { readAfterFailure.add(gen) }) return false
        val damaged = try {
            shelf.verify(kind)
        } catch (@Suppress("TooGenericExceptionCaught") t: RuntimeException) {
            Timber.e(t, "resource pack %s not verified", kind.id)
            false
        }
        if (!damaged) return false
        Timber.w("resource pack %s damaged, found after the host failed on it", kind.id)
        thread(name = "packs-restart", isDaemon = true) {
            try {
                restartHost()
            } catch (@Suppress("TooGenericExceptionCaught") t: RuntimeException) {
                Timber.e(t, "host not restarted after a pack found damaged")
            }
            // counted after the restart, as changed() does: the field refocuses on the new host
            mutableState.update { State(snapshot(), it.generation + 1) }
        }
        return true
    }

    @VisibleForTesting
    var processStartedAt: () -> Long = {
        System.currentTimeMillis() - (SystemClock.elapsedRealtime() - Process.getStartElapsedRealtime())
    }

    private fun charging(): Boolean =
        appContext.getSystemService(Context.BATTERY_SERVICE)?.let { (it as BatteryManager).isCharging } == true

    /**
     * [replace] is asked before copying (hundreds of MB by a wrong tap) when the pack is older than the one there or of another
     * engine. A stream that opens once is refused with a pack there.
     */
    suspend fun import(
        resolver: ContentResolver,
        uri: Uri,
        progress: (Long, Long) -> Unit = { _, _ -> },
        replace: suspend (PackManifest, Replacing) -> Boolean = { _, _ -> true },
    ): ImportResult =
        withContext(Dispatchers.IO) {
            try {
                // the head only, read again by the import; with nothing installed the file is opened once
                val manifest = if (PackKind.entries.none { shelf.installed(it) != null }) {
                    null
                } else {
                    resolver.openInputStream(uri)?.use { shelf.manifestOf(it.buffered(BUFFER)) }
                }
                // one this build or phone cannot use is not offered: the import below refuses it at once
                val replacing = manifest?.let(shelf::replacing)?.takeIf { it.asks }
                if (manifest != null && replacing != null && !replace(manifest, replacing)) {
                    return@withContext ImportResult.KeptNewer(manifest, replacing.installed).also { Timber.i("pack import: %s", describe(it)) }
                }
                val input = resolver.openInputStream(uri) ?: return@withContext ImportResult.Refused(Refusal.Unreadable("cannot open"))
                input.use { import(it, progress) }
            } catch (e: IOException) {
                ImportResult.Refused(Refusal.Unreadable(e.message ?: e.javaClass.simpleName))
            } catch (e: SecurityException) {
                ImportResult.Refused(Refusal.Unreadable(e.message ?: e.javaClass.simpleName))
            }
        }

    suspend fun import(input: InputStream, progress: (Long, Long) -> Unit = { _, _ -> }): ImportResult = importing.withLock {
        withContext(Dispatchers.IO) {
            imported = true
            val result = shelf.import(input.buffered(BUFFER), progress)
            Timber.i("pack import: %s", describe(result))
            if (result is ImportResult.Imported) {
                // imported whatever comes of telling the rest: in use from the next start
                try {
                    changed(listOf(result.manifest.kind))
                } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
                    Timber.e(e, "after a pack import")
                }
            }
            result
        }
    }

    @VisibleForTesting
    var restartHost: () -> Boolean = HostDaemon::restartIfRunning

    private fun changed(kinds: List<PackKind>) {
        // the host restarts first, so engines are remade on the new pack. The host reads no voice pack: no restart to lose composing
        val restartsHost = PackKind.TEXT in kinds
        val restarted = restartsHost && try {
            restartHost()
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            Timber.e(e, "host not restarted after a pack change")
            false
        }
        // an import and a verify may both count: neither lost
        mutableState.update { State(snapshot(), it.generation + 1) }
        // a host not up in time may still read the replaced generation, so it is left for the next start's load
        if (restarted || !restartsHost) leftovers("sweep", shelf::sweep)
    }

    private fun snapshot() = PackKind.entries.associateWith { shelf.status(it) }

    private fun trustedKeys(): List<ByteArray> =
        BuildConfig.PACK_KEYS.split(',').filter { it.isNotBlank() }.map { Base64.decode(it, Base64.DEFAULT) }

    @VisibleForTesting
    internal fun requirements() = mapOf(
        PackKind.TEXT to PackRequirement(
            BuildConfig.PACK_TEXT_MIN_FORMAT..BuildConfig.PACK_TEXT_FORMAT,
            mapOf(PackKind.TEXT.engine to BuildConfig.PACK_TEXT_MIN_VERSION),
        ),
        // one slot, two engines: each held to its own format and oldest version
        PackKind.VOICE to PackRequirement(
            minOf(BuildConfig.PACK_VOICE_FORMAT, BuildConfig.PACK_VOICE_FUN_FORMAT)..maxOf(BuildConfig.PACK_VOICE_FORMAT, BuildConfig.PACK_VOICE_FUN_FORMAT),
            mapOf(PackKind.VOICE.engine to BuildConfig.PACK_VOICE_MIN_VERSION, EngineSupport.FUN to BuildConfig.PACK_VOICE_FUN_MIN_VERSION),
            mapOf(
                PackKind.VOICE.engine to BuildConfig.PACK_VOICE_FORMAT..BuildConfig.PACK_VOICE_FORMAT,
                EngineSupport.FUN to BuildConfig.PACK_VOICE_FUN_FORMAT..BuildConfig.PACK_VOICE_FUN_FORMAT,
            ),
        ),
    )

    // for the log: no paths, no user names
    /** Each kind's pack as the log says it: the startup line and the exported log's header. */
    fun summary(status: (PackKind) -> PackStatus = ::status) = PackKind.entries.joinToString { k -> "${k.id} ${describe(status(k))}" }

    private fun describe(status: PackStatus) = when (status) {
        PackStatus.Missing -> "missing"
        is PackStatus.Ready -> "${status.manifest.engine} v${status.manifest.version} (format ${status.manifest.format})"
        is PackStatus.NeedsUpdate -> "v${status.manifest.version} needs v${status.needed.oldest(status.manifest)} format ${status.needed.formatsOf(status.manifest.engine)}"
        is PackStatus.NeedsNewerApp -> "v${status.manifest.version} ${status.manifest.engine} format ${status.manifest.format}, newer than this app's ${status.needed.formatsOf(status.manifest.engine)}"
        is PackStatus.Damaged -> "v${status.manifest.version} damaged"
    }

    private fun describe(result: ImportResult) = when (result) {
        is ImportResult.Imported -> "${result.manifest.kind.id} ${result.manifest.engine} v${result.manifest.version} imported"
        is ImportResult.AlreadyThere -> "${result.manifest.kind.id} v${result.manifest.version} already there"
        is ImportResult.Refused -> "refused: ${result.why.javaClass.simpleName}"
        is ImportResult.KeptNewer -> "${result.manifest.kind.id} ${result.manifest.engine} v${result.manifest.version} not taken over ${result.installed.engine} v${result.installed.version}"
    }

    private const val BUFFER = 1 shl 16
    private const val VERIFY_AFTER_MS = 30_000L
    private const val CHARGING_POLL_MS = 15L * 60 * 1000
    private const val RECENTLY_MS = 10L * 60 * 1000

    // below the rest, and only the Play build calls it: a line moved above would change the GitHub APK's R8 mapping
    /** [import], only while [still] holds under the import lock: the Play build's pack never replaces one the user imported meanwhile. */
    suspend fun importIf(still: () -> Boolean, input: InputStream): ImportResult? = importing.withLock {
        if (!still()) return@withLock null
        withContext(Dispatchers.IO) {
            imported = true
            val result = shelf.import(input.buffered(BUFFER)) { _, _ -> }
            Timber.i("pack import: %s", describe(result))
            if (result is ImportResult.Imported) {
                try {
                    changed(listOf(result.manifest.kind))
                } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
                    Timber.e(e, "after a pack import")
                }
            }
            result
        }
    }
}
