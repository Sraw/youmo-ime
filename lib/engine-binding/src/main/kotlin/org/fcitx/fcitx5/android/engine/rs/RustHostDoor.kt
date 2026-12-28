/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.rs.ffi.EngineException
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAction
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAnswered
import org.fcitx.fcitx5.android.engine.rs.ffi.RsCandidateEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsFormattedText
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostEvent
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostOut
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostStrings
import org.fcitx.fcitx5.android.engine.rs.ffi.RsLayoutHint
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleFiles
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleInputs
import org.fcitx.fcitx5.android.engine.rs.ffi.RsPlatformFacts
import org.fcitx.fcitx5.android.engine.rs.ffi.RsRetyping
import org.fcitx.fcitx5.android.engine.rs.ffi.RsStatusEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSwitchReason
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RustHost
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import org.fcitx.fcitx5.android.engine.rs.ffi.openHost
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.host.CandidateEntry
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.HostStrings
import org.fcitx.fcitx5.android.host.LayoutHint
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.QuickPhraseEntry
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.host.SwitchReason
import org.fcitx.fcitx5.android.host.Tip

/** What the Rust host told in an entry, in the order it told it: the core's events and what is the platform's to do. */
sealed interface HostTold {
    data class Event(val event: HostEvent) : HostTold

    /** For `QuickPhraseManager.markUsed`. */
    data class QuickPhraseUsed(val entry: QuickPhraseEntry, val at: Long) : HostTold

    /** The editor for a new entry, opened. */
    data object QuickPhraseAdd : HostTold

    /** The profile file's text to write. */
    data class ProfileChanged(val text: String) : HostTold

    /** A module's file changed: [RustHostDoor.conf] gives its text. */
    data class ConfChanged(val path: String) : HostTold
}

/** The engine's last answer in an entry, for what the app shows beside the host (`EngineBridge.follow`, or `failedEvent` where [failed]). */
data class HostAnswered(
    val im: String,
    val failed: Boolean,
    val typing: Boolean,
    val predicting: Boolean,
    val syllables: List<String>,
    val syllablesId: Int,
    val syllablesSaid: List<String>,
    /** 展开候选's bar: lone characters only listed. */
    val singlesOnly: Boolean = false,
    /** The candidate bar's 形: shown, and lit (an aux code being typed). */
    val auxCodeOffered: Boolean = false,
    val auxCodeOn: Boolean = false,
    /** [typing] is of what is written over the keys. */
    val inking: Boolean = false,
    /** Why it [failed], as the engine's door throws it: a pack missing or damaged is told as such. */
    val failure: Exception? = null,
)

/** [nextDue]: the host's next timer (uptime ms), told by the entry rather than asked after it. */
data class HostOut(
    val answer: Boolean,
    val told: List<HostTold>,
    val answered: HostAnswered?,
    val settings: EngineSettings? = null,
    val nextDue: Long? = null,
)

/**
 * The Rust host (`lib/engine-rs/host` behind [RustHost]) typing into [engines], at their clock's time. The settings it
 * sends the engine become [RustEngines.settings]' copy. On the engines' thread; [close] it before them.
 */
class RustHostDoor internal constructor(private val host: RustHost, private val engines: RustEngines) {

    /** An entry, its events decoded; [RustHost]'s entries not named here go through this. */
    fun enter(entry: RustHost.(Time) -> RsHostOut): HostOut = out(host.entry(engines.time()))

    /**
     * An entry that may decode or commit (a key, a pick, the cursor moved), pinned to the big cores.
     * Not the rest: settings or modules sent may start a long-lived thread, which would inherit the mask. Two are started
     * within: Unicode's index at its first use (a key may open it), which ends with its one job; `engine-phrases`, which
     * puts itself back on every core ([org.fcitx.fcitx5.android.device.CorePin.unpin]).
     */
    fun enterPinned(entry: RustHost.(Time) -> RsHostOut): HostOut = out(engines.pinned { host.entry(engines.time()) })

    /** A question; one that may call the engine takes the time. */
    fun <R> ask(question: RustHost.(Time) -> R): R = host.question(engines.time())

    // keys through the engine's JNI door where it has one (the app's), the host's count held till [close]
    private var jni: Long? = engines.jniDoor?.let { host.uniffiCloneHandle() }

    fun sendKey(sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: RsAction? = null): HostOut {
        // a release decodes nothing: not worth the two affinity calls
        val pin: (() -> RsHostOut) -> RsHostOut = if (up) { send -> send() } else engines::pinned
        val door = engines.jniDoor ?: return out(pin { host.sendKey(engines.time(), sym, states, up, virtual, timestamp, payload) })
        // closed as UniFFI's door says it, which the seam answers as empty rather than throwing at the host's callers
        val h = jni ?: throw EngineException.Closed()
        return out(pin { door.hostSendKey(h, engines.time(), sym, states, up, virtual, timestamp, payload) })
    }

    fun sendKey(sym: Int, states: Int, up: Boolean, virtual: Boolean, timestamp: Int, payload: Action?) =
        sendKey(sym, states, up, virtual, timestamp, payload?.let(::rsAction))

    fun tick() = enter { tick(it) }

    /** The engine options' file text; [standIn]: not the user's, which did not read or cannot yet. */
    fun configure(options: String, standIn: Boolean = false) = enter { configure(it, options, standIn) }

    fun setOwnKeys(own: List<String>?) = enter { setOwnKeys(it, own) }

    /** 句首自动大写: whether a word offered at a sentence's start has a capital. */
    fun setSentenceCaps(on: Boolean) = enter { setSentenceCaps(it, on) }

    /** What only the app knows, laid over every settings the host sends: the nine keys' letters, 98's tables there. */
    fun setPlatformFacts(nineKeys: NineKeyLetters, hasWubi98: Boolean) =
        enter { setPlatformFacts(it, RsPlatformFacts(rsNineKeys(nineKeys), hasWubi98)) }

    /** The module files read anew; the app then asks the punctuation keys again and tells the options. */
    fun reload(files: RsModuleFiles) = enter { reloadModules(it, files) }

    /** What was typed, dropped, to be typed again on [keyboard] by [retype]. */
    fun clearTyped(keyboard: String?): Pair<RsRetyping?, HostOut> = host.clearTyped(engines.time(), keyboard).let { it.typing to out(it.out) }

    fun retype(typing: RsRetyping, keyboard: String?) = enterPinned { retype(it, typing, keyboard) }

    fun conf(path: String, old: String?): String? = host.conf(path, old)

    /** Quick input's settings, read by its keys: the nine keys' letters (2's first), the own groups in use, the user's own listed. */
    fun setQuickPhraseHooks(nineKeys: List<String>, ownKeys: List<String>?, withMine: Boolean) = host.setQuickPhraseHooks(nineKeys, ownKeys, withMine)

    fun isEmpty(): Boolean = host.isEmpty()

    fun candidates(offset: Int, limit: Int): List<CandidateEntry> = ask { candidates(it, offset, limit) }.map(::candidateOf)

    /** What candidate [index] says now, of variables; null for another. */
    fun candidateNow(index: Int): String? = ask { candidateNow(it, index) }

    /** Id and text of each. */
    fun candidateActions(index: Int): List<Pair<Int, String>> = ask { candidateActions(it, index) }.map { it.id to it.text }

    fun statusArea(): List<StatusEntry> = host.statusArea().map(::statusOf)

    fun punctuationKeys(): Map<String, String> = host.punctuationKeys().associate { it.key to it.value }

    fun startPunctuationKeys(): Map<String, String> = host.startPunctuationKeys().associate { it.key to it.value }

    fun chinesePunctuationKeys(): Map<String, String> = host.chinesePunctuationKeys().associate { it.key to it.value }

    fun currentInputMethod(): String = host.currentInputMethod()

    fun shownText(text: String): String = ask { shownText(it, text) }

    fun quickPhraseAt(index: Int): QuickPhraseBook.Found? =
        host.quickPhraseAt(index)?.let { QuickPhraseBook.Found(it.key, it.content, it.mine, it.note, it.folder, it.variables) }

    /** The folders 快速输入's open list can be viewed by ("" 未分类); none where its entries are all in one. */
    fun quickListFolders(): List<String> = host.quickListFolders()

    /** The candidates of 快速输入's open list whose entries are in [folder], ＋添加 last. */
    fun quickListRows(folder: String): List<Int> = host.quickListRows(folder)

    /** The profile file's text. */
    fun profile(): String = host.profile()

    /** The engine calls that failed inside a key, by call and input method; on the engines' thread. */
    fun failures(): Map<String, Long> = host.failures().mapValues { it.value.toLong() }

    /** Let go even where the host's close throws (off its thread, reentered): the throw goes on after. */
    fun close() {
        if (engines.host === this) engines.host = null
        try {
            host.closeHost()
        } finally {
            jni?.let(JniDoor::releaseHost)
            jni = null
            host.destroy()
        }
    }

    private fun out(o: RsHostOut): HostOut {
        o.settings?.let(engines::adopt)
        return HostOut(o.answer, o.events.map(::toldOf), o.answered?.let { answeredOf(it, engines::thrown) }, o.settings?.let { engines.settings }, o.nextDue)
    }

    companion object {
        /** The app's translations as the Rust host takes them. */
        fun strings(h: HostStrings): RsHostStrings {
            val o = listOf(Offer.FORGET, Offer.PIN, Offer.UNPIN, Offer.BLOCK, Offer.DELETE_PHRASE, Offer.DELETE_COMMON_WORD, Offer.DEMOTE, Offer.UNDEMOTE)
            val t = listOf(Tip.PunctuationEnabled, Tip.PunctuationDisabled, Tip.TraditionalEnabled, Tip.SimplifiedEnabled)
            val n = h.unicode.names
            return RsHostStrings(
                defaultGroup = h.defaultGroup, half = h.half, offers = o.map(h::offer), tips = t.map(h::tip),
                quickPhraseAux = h.quickPhrase, quickPhraseAdd = h.quickPhraseAdd, quickPhraseHint = h.quickPhraseHint,
                unicodeAux = h.unicode.aux, unicodeHint = h.unicode.hint,
                charNames = listOf(
                    n.cjkIdeograph, n.hangulSyllable, n.nonPrivateHighSurrogate, n.privateHighSurrogate, n.lowSurrogate,
                    n.privateUse, n.tangutIdeograph, n.plane15PrivateUse, n.plane16PrivateUse, n.notAssigned,
                ),
            )
        }

        /** On the engines' thread; [told]: what its making told. */
        fun open(engines: RustEngines, setup: RsHostSetup, modules: RsModuleInputs?): Pair<RustHostDoor, List<HostTold>> {
            val made = openHost(engines.rust as RustEngine, engines.time(), setup, modules)
            return RustHostDoor(made.host, engines).also { engines.host = it } to made.events.map(::toldOf)
        }
    }
}

internal fun answeredOf(a: RsAnswered, thrown: (EngineException) -> Exception) =
    HostAnswered(a.im, a.failure != null, a.typing, a.predicting, a.syllables, a.syllablesId, a.syllablesSaid, a.singlesOnly, a.auxCodeOffered, a.auxCodeOn, a.inking, a.failure?.let(thrown))

internal fun toldOf(e: RsHostEvent): HostTold = when (e) {
    is RsHostEvent.QuickPhraseUsed -> e.entry.let { HostTold.QuickPhraseUsed(QuickPhraseEntry(it.key, it.content, it.note, it.folder, it.variables), e.at) }
    is RsHostEvent.QuickPhraseAdd -> HostTold.QuickPhraseAdd
    is RsHostEvent.ProfileChanged -> HostTold.ProfileChanged(e.text)
    is RsHostEvent.ConfChanged -> HostTold.ConfChanged(e.path)
    else -> HostTold.Event(eventOf(e))
}

private fun eventOf(e: RsHostEvent): HostEvent = when (e) {
    is RsHostEvent.Commit -> HostEvent.Commit(e.text, e.cursor)
    is RsHostEvent.ClientPreedit -> HostEvent.ClientPreedit(formattedOf(e.text))
    is RsHostEvent.InputPanel -> HostEvent.InputPanel(
        formattedOf(e.preedit), formattedOf(e.auxUp), formattedOf(e.auxDown), e.quickPhrase, e.code,
        e.codeSyllables.map { it.first..it.last }, e.syllableListed,
    )
    is RsHostEvent.Candidates -> HostEvent.Candidates(e.total, e.candidates.map(::candidateOf), e.predicting, e.lead, e.leadIn)
    is RsHostEvent.Paged -> HostEvent.Paged(e.candidates.map(::candidateOf), e.cursorIndex, e.hasPrev, e.hasNext, layoutHintOf(e.layoutHint))
    is RsHostEvent.Key -> HostEvent.Key(e.sym, e.states, e.unicode, e.up, e.timestamp)
    is RsHostEvent.DeleteSurrounding -> HostEvent.DeleteSurrounding(e.before, e.after)
    is RsHostEvent.InputMethodChanged -> HostEvent.InputMethodChanged(e.im)
    is RsHostEvent.SwitchInputMethod -> HostEvent.SwitchInputMethod(switchReasonOf(e.reason), e.oldInputMethod)
    is RsHostEvent.StatusArea -> HostEvent.StatusArea(
        e.entries.map(::statusOf), e.im,
        e.punctuation.associate { it.key to it.value }, e.fullWidth,
    )
    is RsHostEvent.PunctuationAsTyped -> HostEvent.PunctuationAsTyped(e.marks.toSet())
    is RsHostEvent.Tip -> HostEvent.Tip(e.text)
    is RsHostEvent.QuickPhraseUsed, is RsHostEvent.QuickPhraseAdd, is RsHostEvent.ProfileChanged, is RsHostEvent.ConfChanged ->
        error("the platform's, not an event: $e")
}

private fun statusOf(s: RsStatusEntry) = StatusEntry(s.id, s.name, s.icon, s.shortText, s.active)

private fun formattedOf(f: RsFormattedText) = FormattedText(f.strings.toTypedArray(), f.flags.toIntArray(), f.cursor)

private fun candidateOf(c: RsCandidateEntry) = CandidateEntry(c.label, c.text, c.comment, readings = c.readings, now = c.now?.let { CandidateWord.Now(it.text, it.template) })

private fun layoutHintOf(h: RsLayoutHint) = when (h) {
    RsLayoutHint.NOT_SET -> LayoutHint.NotSet
    RsLayoutHint.VERTICAL -> LayoutHint.Vertical
    RsLayoutHint.HORIZONTAL -> LayoutHint.Horizontal
}

private fun switchReasonOf(r: RsSwitchReason) = when (r) {
    RsSwitchReason.TRIGGER -> SwitchReason.Trigger
    RsSwitchReason.DEACTIVATE -> SwitchReason.Deactivate
    RsSwitchReason.ALT_TRIGGER -> SwitchReason.AltTrigger
    RsSwitchReason.ACTIVATE -> SwitchReason.Activate
    RsSwitchReason.ENUMERATE -> SwitchReason.Enumerate
    RsSwitchReason.GROUP_CHANGE -> SwitchReason.GroupChange
    RsSwitchReason.CAPABILITY_CHANGED -> SwitchReason.CapabilityChanged
    RsSwitchReason.OTHER -> SwitchReason.Other
}
