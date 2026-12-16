/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.device

import org.fcitx.fcitx5.android.engine.runtime.ModelLevel

/** The native int8 kernel the matrix code runs: it changes speed only, never a sum. */
enum class Kernel { PORTABLE, MLAL, SDOT }

/** Where SDOT was found: the kernel's word, cpuinfo's MIDR list (to be tried on each core first), or nowhere. */
enum class Dotprod { HWCAP, MIDR, NONE }

/** The MIDR route's trial on each core: not needed, passed, to be tried again by the next process, or refused for good. */
enum class SdotTrial { NONE, PASSED, PENDING, FAILED }

/** Why [DeviceProfile.autoLevel] is what it is, kept with the profile; the about page words only OFFLINE and UNREAD: the rest would mean nothing to a user. */
enum class LevelReason { I8MM, NEW_BIG_CORE, LITTLE_ONLY, OFFLINE, UNREAD, NO_DOTPROD, DOTPROD }

/** What the device is decided to be, once per app and system version, from the facts alone. */
data class DeviceProfile(
    val autoLevel: ModelLevel,
    val kernel: Kernel,
    val dotprod: Dotprod,
    /** The big cores to pin typing's computation to; 0 for none (all alike). */
    val bigMask: Long,
    /** Every possible core's MIDR was read. */
    val complete: Boolean,
    val reason: LevelReason,
    /** Each possible core and its MIDR, null where unread. */
    val midrs: List<Pair<Int, Long?>>,
    val trial: SdotTrial = SdotTrial.NONE,
    /** Processes in a row whose trial could not reach every core. */
    val untested: Int = 0,
) {
    val cores: Int get() = midrs.size
    val bigCores: Int get() = java.lang.Long.bitCount(bigMask)
    val unread: Int get() = midrs.count { it.second == null }

    /** The kernel the Rust engine is told; null (the best its CPU reports) for SDOT whose trial has not passed. */
    val rustKernel: String? get() = kernel.name.takeUnless { kernel == Kernel.SDOT && trial != SdotTrial.PASSED }

    /** Every possible core, what a pinned thread is put back on. */
    val possibleMask: Long get() = midrs.fold(0L) { mask, (cpu, _) -> if (cpu < Long.SIZE_BITS) mask or (1L shl cpu) else mask }

    fun logLine(source: String, cpuset: String?): String =
        "device: auto=$autoLevel kernel=$kernel dotprod=$dotprod big=0x${bigMask.toString(16)} complete=$complete " +
            "source=$source midr=[${midrs.joinToString(",") { (cpu, midr) -> "$cpu:${midr?.toString(16) ?: "?"}" }}] cpuset=${cpuset ?: "?"}"

    companion object {
        const val HWCAP_ASIMDDP = 1L shl 20
    }
}
