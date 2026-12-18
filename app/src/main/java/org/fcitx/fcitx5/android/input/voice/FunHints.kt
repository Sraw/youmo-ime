/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice

import android.os.Build
import android.os.PerformanceHintManager
import android.os.Process
import androidx.annotation.RequiresApi
import org.fcitx.fcitx5.android.engine.rs.ffi.HintSessionDoor
import org.fcitx.fcitx5.android.engine.rs.ffi.HintSystemDoor
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunHints
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFunPace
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
 * The enhanced voice's calls told to Android's ADPF (PerformanceHintManager, API 31) where the phone has it: when to
 * tell what is the voice crate's (`fun/hints.rs`), the sessions this side's. One per loaded model, on its recognizer
 * thread but [close].
 */
internal class FunHints(
    tids: () -> IntArray,
    myTid: () -> Int,
    open: (IntArray, Long) -> FunHintSession?,
) {
    private val hints = RsFunHints(System(tids, myTid, open))

    /** Before a call on the recognizer thread: true if the phone was told. */
    fun before(pace: FunPace, draftMs: Long): Boolean = hints.before(RsFunPace.valueOf(pace.name), draftMs)

    /** After it: [ms] it took, negative if it was cut short or failed, which is not reported. */
    fun after(ms: Long) = hints.after(ms)

    /** As the model is let go: from any thread, no call under way. */
    // not the binding's close: a call after it must still answer, telling nothing
    fun close() = hints.letGo()

    private class System(
        private val tids: () -> IntArray,
        private val myTid: () -> Int,
        private val open: (IntArray, Long) -> FunHintSession?,
    ) : HintSystemDoor {
        // the model closed or /proc unread: no threads, which stops the hints as a failing session does
        override fun tids() = guarded { tids.invoke().asList() }.orEmpty()

        override fun myTid() = guarded { myTid.invoke() } ?: -1

        override fun open(tids: List<Int>, ns: Long): HintSessionDoor? =
            guarded { open.invoke(tids.toIntArray(), ns)?.let(::Session) }
    }

    private class Session(private val s: FunHintSession) : HintSessionDoor {
        override fun target(ns: Long) = guarded { s.target(ns) } != null
        override fun report(ns: Long) = guarded { s.report(ns) } != null
        override fun threads(tids: List<Int>) = guarded { s.threads(tids.toIntArray()) }
        override fun efficient(on: Boolean) = guarded { s.efficient(on) }
        override fun end() {
            guarded { s.close() }
        }
    }

    companion object {
        /** [asr]'s, on the phone's ADPF if it has one. */
        fun of(asr: FunAsr) = FunHints(asr::threads, Process::myTid, ::session)

        /** A session from the system: none below API 31, nor where it gives none. */
        fun session(tids: IntArray, ns: Long): FunHintSession? =
            if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.S) Adpf.open(tids, ns) else null

        // the system's binder calls may throw (a thread gone, a session the system dropped): the crate stops telling
        private inline fun <T : Any> guarded(block: () -> T?): T? = try {
            block()
        } catch (@Suppress("TooGenericExceptionCaught") e: RuntimeException) {
            Timber.w(e, "voice hints")
            null
        }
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
