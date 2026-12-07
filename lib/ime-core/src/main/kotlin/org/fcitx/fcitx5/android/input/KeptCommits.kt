/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input

import org.fcitx.fcitx5.android.input.editing.EditingSession

/**
 * On the main thread: each judged at its time, what a field dropped said and written again where asked. Times on the
 * session's commit clock; the platform calls [tick] once [wakeAt] comes, so a replay and the Rust port decide alike.
 */
class KeptCommits(
    private val session: EditingSession,
    private val started: () -> Boolean,
    private val shownChanged: () -> Unit,
) {

    /**
     * The end of what was committed and did not go into the field (a WebView whose view lost the focus as the screen
     * turned takes every write and drops it), "…" before it when cut: kept till tapped ([write]), something else goes
     * in, or the field or keyboard is left. Null with nothing kept.
     */
    val shown: String?
        get() {
            val kept = keptShown.ifEmpty { return null }
            var from = maxOf(0, kept.length - KEPT_SHOWN)
            if (from > 0 && Character.isLowSurrogate(kept[from])) from++
            return if (from > 0) "…" + kept.substring(from) else kept
        }

    private var keptShown = ""

    // one judge at a time, set again for the time a later commit has left; each with the order it was asked in,
    // which a looper keeps between those of one time
    private var judgeAt = NEVER
    private var judgeOrder = 0L
    private var writeAt = NEVER
    private var writeOrder = 0L
    private var asked = 0L

    /** Ms on the session's commit clock the platform is to [tick] at; [NEVER] for none. */
    val wakeAt: Long get() = minOf(judgeAt, writeAt)

    /**
     * Those due by [nowMs], the earliest first and the first asked of a time; one asked during this tick waits for the
     * next, as a looper's post runs after what is already queued (the editor's cursor reports).
     */
    fun tick(nowMs: Long) {
        val upTo = asked
        while (true) {
            val judgeDue = judgeAt <= nowMs && judgeOrder <= upTo
            val writeDue = writeAt <= nowMs && writeOrder <= upTo
            val judgeFirst = judgeAt < writeAt || judgeAt == writeAt && judgeOrder < writeOrder
            if (judgeDue && (!writeDue || judgeFirst)) {
                judgeAt = NEVER
                judge()
            } else if (writeDue) {
                writeAt = NEVER
                val commits = session.commits
                if (commits.toWrite && !commits.isWaiting) write()
            } else {
                return
            }
        }
    }

    private fun judge() {
        // set for a commit before the one waiting now: not this one's time yet
        if (session.commits.waitLeft() == 0L) session.judgeCommit()
        changed()
    }

    /** Written first, synchronously: after it the order would be reversed, and that commit landing would not let it go. */
    fun writeBeforeCommit() {
        val commits = session.commits
        if (!commits.toWrite || commits.isWaiting) return
        writeAt = NEVER
        write()
    }

    fun changed() {
        val commits = session.commits
        val now = commits.clock()
        // written once the session is done with what ended the wait (a cursor report, a deletion), not in the middle of it
        if (commits.toWrite && !commits.isWaiting) {
            writeAt = now
            writeOrder = ++asked
        }
        if (commits.isWaiting && judgeAt == NEVER) {
            judgeAt = now + commits.waitLeft()
            judgeOrder = ++asked
        }
        if (commits.kept == keptShown) return
        keptShown = commits.kept
        shownChanged()
    }

    /** While a later commit waits, written once that one is judged: now, it would join it and be kept after it. */
    fun write() {
        val commits = session.commits
        // between onFinishInput and the next start the connection is a finished one, which takes the text and drops it
        if (!started()) return
        if (session.composing.isNotEmpty()) {
            // something composes by the time a wait ends: not written over it; the line stays, to tap again
            commits.toWrite = false
            return
        }
        if (commits.isWaiting) {
            commits.toWrite = true
            return
        }
        val text = commits.take()
        // the session's commit alone: the first try was already told as typed (the journal, the context)
        if (text.isNotEmpty()) session.commitText(text)
    }

    fun cancel() {
        judgeAt = NEVER
        writeAt = NEVER
    }

    companion object {
        const val NEVER = Long.MAX_VALUE

        // code units, its end
        private const val KEPT_SHOWN = 24
    }
}
