/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Build
import android.os.PerformanceHintManager
import android.os.Process
import androidx.annotation.RequiresApi
import org.fcitx.fcitx5.android.funasr.FunAsr
import org.fcitx.fcitx5.android.input.voice.funasr.FunPace
import org.fcitx.fcitx5.android.utils.appContext
import timber.log.Timber

/** One ADPF hint session as [FunHints] uses it: what a level lacks says false, or does nothing. */
internal interface FunHintSession {
    fun target(ns: Long)
    fun report(ns: Long)

    /** API 34's setThreads; false below it. */
    fun threads(tids: IntArray): Boolean

    /** API 35's setPreferPowerEfficiency; false below it. */
    fun efficient(on: Boolean): Boolean

    fun close()
}

/**
 * The enhanced voice's calls told to Android's ADPF (PerformanceHintManager, API 31) where the phone has it: live
 * ticks in one session, their target the time FunTalk gives them; everything else in another, its target below any
 * call, so the clocks stay up. Both over the threads a call runs on ([tids]: the caller's first), made at the first
 * call told; a call not told (a hot phone's) closes them, made again for the next told. No session given, or any call
 * to one failing: nothing told till [close], as on a phone without ADPF.
 * One per loaded model, on its recognizer thread but [close].
 */
internal class FunHints(
    private val tids: () -> IntArray,
    private val myTid: () -> Int,
    private val open: (IntArray, Long) -> FunHintSession?,
) {
    private var draft: FunHintSession? = null
    private var fast: FunHintSession? = null
    private var threads = IntArray(0)
    private var draftNs = 0L
    private var efficient = false
    // a tick past its target with it on: it did not help (the threads put on slower cores), not tried again
    private var efficiencyOff = false
    private var off = false
    // the session the call under way reports to
    private var current: FunHintSession? = null

    /** Before a call on the recognizer thread: true if the phone was told. */
    @Synchronized
    fun before(pace: FunPace, draftMs: Long): Boolean {
        current = null
        if (off) return false
        if (pace == FunPace.NONE) {
            // a hot phone's: what the fast session raised must not stay on its threads till the model is let go
            closeSessions()
            return false
        }
        return guarded {
            val ns = if (pace == FunPace.DRAFT) maxOf(draftMs, 1) * NS_PER_MS else FAST_TARGET_NS
            val d = ready(ns) ?: return@guarded false
            current = if (pace == FunPace.DRAFT) {
                if (ns != draftNs) d.target(ns)
                draftNs = ns
                if (!efficient && !efficiencyOff) efficient = d.efficient(true)
                d
            } else {
                // the two share threads: the ticks' leaning to power must not hold the text the user waits for
                if (efficient) efficient = !d.efficient(false)
                fast
            }
            true
        }
    }

    /** After it: [ms] it took, negative if it was cut short or failed, which is not reported. */
    @Synchronized
    fun after(ms: Long) {
        val s = current ?: return
        current = null
        if (ms < 0 || off) return
        guarded {
            s.report(maxOf(ms, 1) * NS_PER_MS)
            if (s === draft && efficient && ms * NS_PER_MS > draftNs) {
                efficient = !s.efficient(false)
                efficiencyOff = true
            }
            true
        }
    }

    /** As the model is let go: from any thread, no call under way. */
    @Synchronized
    fun close() {
        off = true
        closeSessions()
    }

    // the sessions over the calling thread and its pool, made or moved to it: the recognizer's thread may be replaced
    private fun ready(draftNs: Long): FunHintSession? {
        val me = myTid()
        val d = draft
        if (d != null && threads.firstOrNull() == me) return d
        val ids = if (threads.firstOrNull() == me) threads else tids()
        if (ids.isEmpty() || ids[0] != me) return stopped()
        if (d != null && d.threads(ids) && fast?.threads(ids) == true) {
            threads = ids
            return d
        }
        closeSessions()
        val made = open(ids, draftNs)
        val madeFast = made?.let { open(ids, FAST_TARGET_NS) }
        if (made == null || madeFast == null) {
            made?.close()
            return stopped()
        }
        draft = made
        fast = madeFast
        threads = ids
        this.draftNs = draftNs
        return made
    }

    private fun stopped(): FunHintSession? {
        stop()
        return null
    }

    private fun stop(): Boolean {
        off = true
        closeSessions()
        return false
    }

    private fun closeSessions() {
        val d = draft
        val f = fast
        draft = null
        fast = null
        current = null
        efficient = false
        draftNs = 0L
        d?.let(::closeQuietly)
        f?.let(::closeQuietly)
    }

    private fun closeQuietly(s: FunHintSession) = try {
        s.close()
    } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
        Timber.w(e, "voice hints close")
    }

    // the system's binder calls may throw (a thread gone, a session the system dropped): as without ADPF then
    private inline fun guarded(block: () -> Boolean): Boolean = try {
        block()
    } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
        Timber.w(e, "voice hints")
        stop()
    }

    companion object {
        // shorter than any call: each one late, so the system keeps raising the clocks it can
        const val FAST_TARGET_NS = 100 * NS_PER_MS

        /** [asr]'s, on the phone's ADPF if it has one. */
        fun of(asr: FunAsr) = FunHints(asr::threads, Process::myTid, ::session)

        /** A session from the system: none below API 31, nor where it gives none. */
        fun session(tids: IntArray, ns: Long): FunHintSession? =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Adpf.open(tids, ns) else null
    }
}

@RequiresApi(Build.VERSION_CODES.S)
private class Adpf(private val s: PerformanceHintManager.Session) : FunHintSession {
    override fun target(ns: Long) = s.updateTargetWorkDuration(ns)

    override fun report(ns: Long) = s.reportActualWorkDuration(ns)

    override fun threads(tids: IntArray): Boolean = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
        s.setThreads(tids)
        true
    } else {
        false
    }

    override fun efficient(on: Boolean): Boolean = if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.VANILLA_ICE_CREAM) {
        s.setPreferPowerEfficiency(on)
        true
    } else {
        false
    }

    override fun close() = s.close()

    companion object {
        fun open(tids: IntArray, ns: Long): FunHintSession? =
            appContext.getSystemService(PerformanceHintManager::class.java)?.createHintSession(tids, ns)?.let(::Adpf)
    }
}
