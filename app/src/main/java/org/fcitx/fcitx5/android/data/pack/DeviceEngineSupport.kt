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

/** The enhanced voice pack needs the CPU its native code is built for (dot product, half precision) and the memory its models take. */
internal class DeviceEngineSupport(private val cpuMissing: () -> Int, private val totalMemory: () -> Long) : EngineSupport {

    override fun refusal(engine: String): Refusal.Unsupported.Reason? = when {
        engine != EngineSupport.FUN -> null
        cpuMissing() != 0 -> Refusal.Unsupported.Reason.CPU
        totalMemory() < MIN_MEMORY -> Refusal.Unsupported.Reason.MEMORY
        else -> null
    }

    companion object {
        // a 6 GB phone reports 5.5–5.8 GiB of it
        const val MIN_MEMORY = 5L shl 30

        fun of(context: Context) = DeviceEngineSupport(::funCpuMissing) {
            val info = ActivityManager.MemoryInfo()
            (context.getSystemService(Context.ACTIVITY_SERVICE) as ActivityManager).getMemoryInfo(info)
            info.totalMem
        }

        // the library not loading (not in this APK, or its ABI not the phone's) runs nothing either
        private fun funCpuMissing(): Int = try {
            FunAsr.cpuMissing()
        } catch (e: LinkageError) {
            Timber.w("funasr not loaded: %s", e.javaClass.simpleName)
            -1
        }
    }
}
