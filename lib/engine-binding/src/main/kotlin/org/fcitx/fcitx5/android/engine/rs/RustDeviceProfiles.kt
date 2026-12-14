/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.device.CpuFacts
import org.fcitx.fcitx5.android.device.DeviceProfile
import org.fcitx.fcitx5.android.device.DeviceProfiles
import org.fcitx.fcitx5.android.device.Dotprod
import org.fcitx.fcitx5.android.device.Kernel
import org.fcitx.fcitx5.android.device.LevelReason
import org.fcitx.fcitx5.android.device.ProfileStore
import org.fcitx.fcitx5.android.device.SdotChecks
import org.fcitx.fcitx5.android.device.SdotResult
import org.fcitx.fcitx5.android.device.SdotTrial
import org.fcitx.fcitx5.android.device.release
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCoreFacts
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCpuFacts
import org.fcitx.fcitx5.android.engine.rs.ffi.RsDeviceProfile
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSdotResult
import org.fcitx.fcitx5.android.engine.rs.ffi.deviceProfileOpen
import org.fcitx.fcitx5.android.engine.runtime.ModelLevel

/**
 * The process's one [DeviceProfile] as `youmo-settings` decides it, the decision every platform makes; ime-core's
 * [DeviceProfiles] stays as its oracle in tests. [get] throws a [LinkageError] where the library does not load.
 */
class RustDeviceProfiles(
    private val store: ProfileStore,
    private val key: String,
    private val facts: () -> CpuFacts,
    private val checks: SdotChecks?,
    private val cpuset: () -> String? = { null },
    private val trialKey: String = key,
) {
    private var profile: DeviceProfile? = null

    /** Decided on the first caller's thread, which a trial leaves on every possible core. */
    @Synchronized
    fun get(): DeviceProfile = profile ?: load().also { profile = it }

    private fun load(): DeviceProfile {
        val saved = store.read()
        var probed = false
        val opened = deviceProfileOpen(saved, key, trialKey, null, checks != null)
            ?: checkNotNull(deviceProfileOpen(saved, key, trialKey, facts().also { probed = true }.rs(), checks != null))
        opened.writes.forEach { store.write(it) }
        val trial = opened.trial
        val made = if (trial == null || checks == null || !store.write(trial.mark())) {
            opened.profile
        } else {
            trial.tried(checks.trial(trial.cpus(), trial.possible().toLong())).also { store.write(it.write) }.profile
        }.toKotlin()
        CoreLog.d { made.logLine(if (probed) "probed" else "stored", cpuset()) }
        return made
    }

    private fun CpuFacts.rs() = RsCpuFacts(
        arm64, hwcap.toULong(), hwcap2.toULong(),
        cores.map { RsCoreFacts(it.id.toUInt(), it.midr?.toULong(), it.capacity?.toULong(), it.maxFreq?.toULong()) },
    )

    // the trial's native calls in the order the door gives; ELSEWHERE where a core cannot be reached
    private fun SdotChecks.trial(cpus: List<UInt>, possible: Long): RsSdotResult {
        try {
            for (cpu in cpus) {
                if (cpu >= Long.SIZE_BITS.toUInt() || set(1L shl cpu.toInt()) < 0) return RsSdotResult.ELSEWHERE
                when (sdotSelfTest(cpu.toInt())) {
                    SdotResult.PASSED -> {}
                    SdotResult.ELSEWHERE -> return RsSdotResult.ELSEWHERE
                    SdotResult.FAILED -> return RsSdotResult.FAILED
                }
            }
            return RsSdotResult.PASSED
        } finally {
            release(possible)
        }
    }

    // the names are the same on both sides
    private fun RsDeviceProfile.toKotlin() = DeviceProfile(
        ModelLevel.valueOf(autoLevel.name), Kernel.valueOf(kernel.name), Dotprod.valueOf(dotprod.name), bigMask.toLong(), complete,
        LevelReason.valueOf(reason.name), midrs.map { it.cpu.toInt() to it.midr?.toLong() }, SdotTrial.valueOf(trial.name), untested.toInt(),
    )
}
