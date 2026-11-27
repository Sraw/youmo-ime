/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.pack

import android.app.ActivityManager
import android.content.Context
import org.fcitx.fcitx5.android.funasr.FunAsr
import org.fcitx.fcitx5.android.pack.EngineSupport
import org.fcitx.fcitx5.android.pack.Refusal
import timber.log.Timber

/**
 * The enhanced voice pack needs its native code in this APK, the CPU it is built for (dot product, half precision) and the
 * memory its models take. [cpuMissing]: fa.h's missing FA_CPU_* bits, null if the library does not load.
 */
internal class DeviceEngineSupport(private val cpuMissing: () -> Int?, private val totalMemory: () -> Long) : EngineSupport {

    override fun refusal(engine: String): Refusal.Unsupported.Reason? {
        if (engine != EngineSupport.FUN) return null
        val missing = cpuMissing() ?: return Refusal.Unsupported.Reason.RUNTIME
        return when {
            missing != 0 -> Refusal.Unsupported.Reason.CPU
            totalMemory() < MIN_MEMORY -> Refusal.Unsupported.Reason.MEMORY
            else -> null
        }
    }

    companion object {
        // a 6 GB phone reports 5.5–5.8 GiB of it
        const val MIN_MEMORY = 5L shl 30

        fun of(context: Context) = DeviceEngineSupport(::funCpuMissing) {
            val info = ActivityManager.MemoryInfo()
            (context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(info)
            info.totalMem
        }

        // the library not in this APK (an x86_64 build) or not loading: not the CPU's fault, whatever it lacks
        internal fun funCpuMissing(): Int? = try {
            FunAsr.cpuMissing()
        } catch (e: LinkageError) {
            Timber.w("funasr not loaded: %s", e.javaClass.simpleName)
            null
        }
    }
}
