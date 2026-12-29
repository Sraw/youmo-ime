/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

/**
 * 改错后问要不要记住, by the board crate's `voice_ask`: a talk's text handed over whole once the talk is over and the last of
 * it in, for the engine to follow; then what else goes in reported while the engine follows it. Main thread. Where the
 * library did not load nothing is asked.
 */
class RustVoiceAsk {
    private val kept = KeyPolicyDoor.Kept(71)

    /** The talk whose text goes in now ([voice]). */
    var putting: Int? = null
        private set

    /** `voice_ask::Put`, in its order. */
    enum class Put {
        NONE,

        REPORT,

        /** typed while a talk lasts */
        END,
    }

    /** `voice_ask::Said`, in its order. */
    enum class Said { HINT, REMEMBER, ALWAYS, REMEMBERED, ALWAYS_DONE, FAILED }

    /** `voice_ask::Now`: the switch and the field, as they are when asked. */
    class Now(on: Boolean, sensitive: Boolean, started: Boolean) {
        internal val bits = bits(on, sensitive, started)
    }

    /** The last talk's window is left open: a talk that puts nothing in leaves it as it was. */
    fun began() {
        kept.tell(0)
    }

    fun ended(): String? = kept.call(0)?.text()

    fun posting(): Int = kept.tell(1)?.toInt() ?: 0

    fun landed(talk: Int, inField: Boolean): String? = kept.call(1) { number(talk).flag(inField) }?.text()

    /** Gathered if that talk is the one now, never reported. */
    inline fun <T> voice(talk: Int, block: () -> T): T {
        voicing(true, talk)
        try {
            return block()
        } finally {
            voicing(false, talk)
        }
    }

    val talkNow: Int get() = kept.tell(2)?.toInt() ?: 0

    @PublishedApi
    internal fun voicing(on: Boolean, talk: Int) {
        putting = talk.takeIf { on }
        kept.tell(3, talk.toLong(), if (on) 1 else 0)
    }

    fun putIn(text: String): Put = kept.call(2) { text(text) }?.let { Put.entries[it.number()] } ?: Put.NONE

    /** Whether the engine is given the talk's text, else its following ends. */
    fun told(now: Now): Boolean = kept.tell(4, 0, now.bits) == 1L

    val window: Int get() = kept.tell(5)?.toInt() ?: 0

    /** The engine's answer to a report of [window]'s: whether to read the field, for it to confirm what it [asked]. */
    fun replied(window: Int, open: Boolean, asked: Boolean, now: Now): Boolean =
        kept.tell(6, window.toLong(), now.bits or (bits(open, asked) shl 3)) == 1L

    /** What is said of an ask confirmed; null for nothing. */
    fun says(window: Int, hint: Boolean, always: Boolean, hinted: Boolean, now: Now): Said? =
        said(kept.tell(7, window.toLong(), now.bits or (bits(hint, always, hinted) shl 3)))

    /** What is said once the word was [added], or not. */
    fun after(added: Boolean, always: Boolean): Said = said(kept.tell(8, added, if (always) 1 else 0)) ?: Said.FAILED

    fun reset() {
        kept.tell(9)
    }

    private fun said(told: Long?): Said? = Said.entries.getOrNull((told ?: -1).toInt())

    companion object {
        /** Whether the engine is given voice's text in the field, its talks' stretches too: the switch [on], the field not [sensitive]. Any thread. */
        fun asks(on: Boolean, sensitive: Boolean): Boolean = KeyPolicyDoor.ask(540) { flag(on).flag(sensitive) }?.flag() == true
    }
}
