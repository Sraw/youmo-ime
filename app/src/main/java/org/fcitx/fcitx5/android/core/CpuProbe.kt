/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import android.content.Context
import android.content.SharedPreferences
import android.os.Build
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.device.BigCorePin
import org.fcitx.fcitx5.android.device.CoreFacts
import org.fcitx.fcitx5.android.device.CorePin
import org.fcitx.fcitx5.android.device.CpuFacts
import org.fcitx.fcitx5.android.device.DeviceProfile
import org.fcitx.fcitx5.android.device.Kernel
import org.fcitx.fcitx5.android.device.ProfileStore
import org.fcitx.fcitx5.android.device.SdotChecks
import org.fcitx.fcitx5.android.device.SdotResult
import org.fcitx.fcitx5.android.device.SdotTrial
import org.fcitx.fcitx5.android.engine.rs.RustDeviceProfiles
import timber.log.Timber
import org.fcitx.fcitx5.android.utils.appContext
import java.io.File
import java.io.IOException
import java.nio.ByteBuffer
import kotlin.concurrent.thread

/** The CPU's raw facts, read under [root] (`/` on a device): no decision here. */
class CpuProbe(private val root: File, private val native: CpuNative?, private val arm64: Boolean) {

    fun facts(): CpuFacts {
        val caps = native?.hwcaps()
        // an offline core has no regs/ directory; /proc/cpuinfo lists the online alone, so it is a fallback, not more
        val cpuinfo by lazy { CpuFacts.midrsOfCpuinfo(read("proc/cpuinfo").orEmpty()) }
        val cores = CpuFacts.cpuList(read("sys/devices/system/cpu/possible").orEmpty()).map { cpu ->
            val dir = "sys/devices/system/cpu/cpu$cpu"
            CoreFacts(
                cpu,
                midr = number("$dir/regs/identification/midr_el1") ?: cpuinfo[cpu],
                capacity = number("$dir/cpu_capacity"),
                maxFreq = number("$dir/cpufreq/cpuinfo_max_freq"),
            )
        }
        return CpuFacts(arm64, caps?.getOrNull(0) ?: 0, caps?.getOrNull(1) ?: 0, cores)
    }

    /** This process's cpuset as `Cpus_allowed_list` says, for the log alone: it changes as the app moves between groups. */
    fun cpuset(): String? = read("proc/self/status")?.lineSequence()
        ?.firstOrNull { it.startsWith("Cpus_allowed_list:") }?.substringAfter(':')?.trim()

    private fun number(path: String) = read(path)?.let(CpuFacts::number)

    // SELinux denies some of these on some devices: unreadable is unknown
    private fun read(path: String): String? = try {
        File(root, path).readText()
    } catch (_: IOException) {
        null
    } catch (_: SecurityException) {
        null
    }
}

/** The process's [DeviceProfile], shared by the engine and the settings so the CPU is probed and tried once. */
object ThisDevice {
    private const val PREFS = "device_profile"
    private const val ROBOLECTRIC = "robolectric"

    /** What the about page names without the libraries. */
    private const val NONE = "JVM"

    /** What JVM tests get under Robolectric: nothing read, the medium level, never the host's default high. */
    val TEST_FACTS = CpuFacts(arm64 = false, hwcap = 0, hwcap2 = 0, cores = emptyList())

    @Volatile
    private var made: (() -> DeviceProfile)? = null

    /** The decision, made once: [RustDeviceProfiles.get]. */
    var profiles: () -> DeviceProfile
        get() = made ?: synchronized(this) { made ?: create(appContext).also { made = it } }
        // under the lock: a warm-up creating the profiles meanwhile would replace the test's
        @VisibleForTesting set(value) = synchronized(this) {
            made = value
            decided = false
            failed = false
        }

    @Volatile
    private var decided = false

    // a library that did not load does not load later in this process: not tried, nor its stack logged, at each read
    @Volatile
    private var failed = false

    /**
     * Decided on the caller's thread the first time: a few milliseconds, the SDOT trial included. Null where the engine's
     * library did not load or the decision failed (a panic is uniffi's InternalException, a kotlin.Exception): nothing
     * decides without it.
     */
    val profile: DeviceProfile?
        get() = if (failed) {
            null
        } else {
            try {
                profiles()
            } catch (e: LinkageError) {
                Timber.w(e, "device profile: the engine did not load")
                failed = true
                null
            } catch (@Suppress("TooGenericExceptionCaught") e: Exception) {
                Timber.w(e, "device profile: the engine failed")
                failed = true
                null
            }
        }.also { if (!decided) decided = true }

    /**
     * Decides [profile] on a thread of its own, so a settings page asking next need not probe and try on the main thread;
     * none once decided (each rotation calls it).
     */
    fun warm(): Thread? {
        if (decided) return null
        return thread(name = "device-profile") {
            runCatching { profile }.onFailure { Timber.w(it, "device profile not decided early") }
        }
    }

    @VisibleForTesting
    fun forget() = synchronized(this) {
        made = null
        decided = false
        failed = false
    }

    /** The kernel the Rust engine runs while it is the engine in use, null otherwise; registered where it is built. */
    @Volatile
    var rustKernel: () -> String? = { null }

    /** The int8 loop the engine in use runs, else the profile's, for the about page. */
    val kernelName: String
        get() = rustKernel() ?: NativeCpu.loaded?.let { profile?.kernel?.name } ?: NONE

    /** The profile's kernel as the Rust engine is told it ([DeviceProfile.rustKernel]). */
    val rustKernelWanted: String? get() = profile?.rustKernel

    @Volatile
    private var madePin: CorePin? = null

    /** The engine's stretches pinned to the big cores; [CorePin.NONE] without the library or a profile. */
    var pin: CorePin
        get() = madePin ?: synchronized(this) { madePin ?: makePin().also { madePin = it } }
        @VisibleForTesting set(value) {
            madePin = value
        }

    private fun makePin(): CorePin {
        val native = NativeCpu.loaded ?: return CorePin.NONE
        val profile = profile ?: return CorePin.NONE
        return BigCorePin(checks(native), profile.bigMask, profile.possibleMask)
    }

    private fun create(context: Context): () -> DeviceProfile {
        val native = NativeCpu.loaded
        val probe = CpuProbe(File("/"), native, Build.SUPPORTED_ABIS.firstOrNull() == "arm64-v8a")
        // device-protected: the same profile before the first unlock and after
        val store = PrefsProfileStore(context.createDeviceProtectedStorageContext().getSharedPreferences(PREFS, Context.MODE_PRIVATE))
        // JVM tests: never the host's /sys and /proc, which differ from machine to machine, nor a trial on the host
        if (Build.FINGERPRINT == ROBOLECTRIC) return RustDeviceProfiles(store, key(), { TEST_FACTS }, null)::get
        return RustDeviceProfiles(store, key(), probe::facts, native?.let(::checks), probe::cpuset, trialKey = Build.FINGERPRINT)::get
    }

    // an app or system update may bring another kernel or other rules; a debug build's commit, rules changed in development
    private fun key() = "${Build.FINGERPRINT}|${BuildConfig.VERSION_CODE}|${BuildConfig.BUILD_GIT_HASH}"

    fun checks(native: CpuNative): SdotChecks = object : SdotChecks {
        override fun set(mask: Long) = native.affinitySet(mask)
        override fun sdotSelfTest(cpu: Int) = when (native.sdotSelfTest(cpu)) {
            CpuNative.SDOT_PASSED -> SdotResult.PASSED
            CpuNative.SDOT_ELSEWHERE -> SdotResult.ELSEWHERE
            else -> SdotResult.FAILED
        }
    }
}

/** [ProfileStore] on [prefs]: values not strings are not the profile's and read as absent. */
class PrefsProfileStore(private val prefs: SharedPreferences) : ProfileStore {
    override fun read(): Map<String, String> = prefs.all.mapNotNull { (k, v) -> (v as? String)?.let { k to it } }.toMap()

    // commit, not apply: the SDOT trial's mark must be on disk before an instruction that may kill the process
    override fun write(values: Map<String, String?>): Boolean =
        prefs.edit().apply { values.forEach { (k, v) -> if (v == null) remove(k) else putString(k, v) } }.commit()
}
