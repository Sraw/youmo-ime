/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import org.fcitx.fcitx5.android.engine.runtime.EngineEvent
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.host.EngineHost
import java.io.File
import java.util.Collections

/** Pinyin as far as a case needs: letters are the preedit, Backspace takes one off, two candidates, a pick commits one. */
class ScriptedEngine(
    private val home: File,
    // a space picks 你 of more than three letters typed and leaves the rest, as pinyin does when its first candidate is a word of them
    private val spacePicksPart: Boolean = false,
) : KotlinHost.EngineSide, EngineHost {
    val events: MutableList<Int> = Collections.synchronizedList(ArrayList())

    /** The input method of each of [events]. */
    val ims: MutableList<String> = Collections.synchronizedList(ArrayList())

    /** What went to an input method not shown ([KotlinHost.EngineSide.aside]), as input method and payload. */
    val asides: MutableList<Pair<String, Action?>> = Collections.synchronizedList(ArrayList())

    val payloads: MutableList<Action?> = Collections.synchronizedList(ArrayList())
    val settings: MutableList<EngineSettings> = Collections.synchronizedList(ArrayList())
    private var typed = ""

    override val host: EngineHost get() = this
    override fun data() = HostConfig(File(home, "data"), writable = true)

    // an older build's tree of files reads in place
    override fun config() = HostConfig(File(home, "config"), writable = true)
    override fun start() = Unit
    override fun close(waits: Boolean) = Unit

    override fun aside(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?) {
        asides += im to payload
    }

    override fun event(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot {
        events += event
        ims += im
        if (event == EngineEvent.CHAR) payloads += payload
        var commit = ""
        when (event) {
            EngineEvent.CHAR -> if (spacePicksPart && arg == ' '.code && typed.length > 3) {
                commit = WORDS[1]
                typed = typed.drop(2)
            } else if (arg !in 'a'.code..'z'.code) {
                return idle()
            } else {
                typed += arg.toChar()
            }
            EngineEvent.PICK -> if (typed.isNotEmpty()) {
                commit = WORDS[arg]
                typed = ""
            }
            EngineEvent.RESET -> typed = ""
            // with nothing typed it is the field's
            EngineEvent.BACKSPACE -> if (typed.isNotEmpty()) typed = typed.dropLast(1) else return idle()
            // Return commits pinyin's raw letters
            EngineEvent.ENTER -> if (typed.isNotEmpty()) {
                commit = typed
                typed = ""
            } else {
                return idle()
            }
            else -> return idle()
        }
        val shown = if (typed.isEmpty()) emptyList() else WORDS
        return Snapshot(commit, typed, shown, 0, false, false, handled = true, predicting = false)
    }

    private fun idle() = Snapshot("", typed, emptyList(), 0, false, false, handled = false, predicting = false)

    override fun candidates(im: String, from: Int, count: Int) =
        (if (typed.isEmpty()) emptyList() else WORDS).drop(from).take(count).map { Choice(it) }

    override fun offers(im: String, index: Int) = emptySet<Offer>()

    override fun settings(settings: EngineSettings) {
        this.settings += settings
    }

    companion object {
        val WORDS = listOf("你好", "你")
    }
}
