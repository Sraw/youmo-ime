/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input

import android.view.MotionEvent
import android.view.inputmethod.EditorInfo
import android.view.inputmethod.InputConnection
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.keyboard.KeyAction
import org.fcitx.fcitx5.android.input.keyboard.KeyActionListener

/** What the debug build's recorder (BoardRecorder, ime-core's BoardDump) is told. Main thread, but [connection]. */
object BoardLog {

    interface Sink {
        fun touch(view: InputView, ev: MotionEvent)
        fun action(action: KeyAction, source: KeyActionListener.Source)
        fun reply(event: HostEvent)
        /** [open]: the field was open before the recording began, its text read from here. */
        fun started(info: EditorInfo, restarting: Boolean, im: String, enabled: List<String>, open: InputConnection? = null)
        fun selection(oldStart: Int, oldEnd: Int, newStart: Int, newEnd: Int, candidatesStart: Int, candidatesEnd: Int)

        /** The connection every edit goes through while recording; [ic] itself otherwise. */
        fun connection(ic: InputConnection): InputConnection
    }

    // a release (or benchmark) build never takes a sink, so it can never record what is typed
    @Volatile
    var sink: Sink? = null
        set(value) {
            if (BuildConfig.DEBUG) field = value
        }

    /** [ev] itself, told to the sink first if there is one. */
    fun touched(view: InputView, ev: MotionEvent): MotionEvent = ev.also { sink?.touch(view, it) }

    /** The service, while it runs: tells [Sink.started] of the field open now, if any, so a recording begun in it says where it types. Main thread. */
    @Volatile
    var opened: ((Sink) -> Unit)? = null
        set(value) {
            if (BuildConfig.DEBUG) field = value
        }
}
