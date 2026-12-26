/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2021-2023 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import kotlinx.coroutines.flow.SharedFlow
import org.fcitx.fcitx5.android.data.punctuation.PunctuationMapEntry
import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.handwriting.InkReading
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.pinyin.Touch
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.rs.ffi.RsVoiceSet
import org.fcitx.fcitx5.android.engine.runtime.ImportLayer
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.QuickPhraseBook
import org.fcitx.fcitx5.android.host.Retyping
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones

/**
 * What the host last said, kept by it: each is read where it lies, on any thread, with nothing dispatched or waited for
 * ([HostConnection.cached][org.fcitx.fcitx5.android.daemon.HostConnection.cached]). Nothing that works or suspends goes here.
 */
interface HostCached {

    val eventFlow: SharedFlow<HostEvent>

    val isReady: Boolean

    val inputMethodEntryCached: InputMethodEntry

    /** [InputMethodsApi.enabledIme] as last changed: 选输入法's menu opens at a swipe's threshold, no time to ask the host. */
    val enabledImeCached: List<InputMethodEntry>

    val statusAreaCached: List<StatusEntry>

    /** Null while no host has said (none started, or stopped). */
    val punctuationCached: Map<String, String>?

    val fullWidthCached: Boolean

    val clientPreeditCached: FormattedText

    val inputPanelCached: HostEvent.InputPanel

    /** The one test of "something typed" (联想's words alone are not); exact in a fcitx job, while main's mirror lags. */
    val composingCached: Boolean get() = clientPreeditCached.isNotEmpty() || inputPanelCached.preedit.isNotEmpty()

    /** So a remade view shows the engine's candidates, not an empty bar; EMPTY once a page ([pagedCached]) was sent since. */
    val candidatesCached: HostEvent.Candidates

    /** For the hardware keyboard's window; EMPTY once a bulk list was sent since. */
    val pagedCached: HostEvent.Paged
}

/** Every call is dispatched to the fcitx thread, so any coroutine may call. */
interface HostApi : HostCached, TypingApi, InputMethodsApi, EngineSettingsApi, PunctuationApi, LexiconApi, LearningApi {

    suspend fun save()

    suspend fun reloadConfig()
}

interface TypingApi {

    /** [touch]: where a tap fell and its neighbours, carried with the key. */
    suspend fun sendKey(key: String, states: UInt = 0u, code: Int = 0, up: Boolean = false, timestamp: Int = -1, touch: Touch? = null)

    suspend fun sendKey(c: Char, states: UInt = 0u, code: Int = 0, up: Boolean = false, timestamp: Int = -1)

    suspend fun sendKey(sym: Int, states: UInt = 0u, code: Int = 0, up: Boolean = false, timestamp: Int = -1)

    suspend fun sendKey(sym: KeySym, states: KeyStates, code: Int = 0, up: Boolean = false, timestamp: Int = -1, touch: Touch? = null)

    /** False if the list changed under a tap and another word is at [idx]; a null [text] (a key's pick) is not checked. */
    suspend fun select(idx: Int, text: String? = null): Boolean

    /** What is typed goes in: the first candidate, and what a pick and it leave. */
    suspend fun commitFirst()
    suspend fun isEmpty(): Boolean

    /** [drop] drops what is typed instead of committing it. */
    suspend fun reset(drop: Boolean = false)

    /** False where none show; the 联想 setting stays. */
    suspend fun dropPredictions(): Boolean

    /**
     * Whether to say that the candidates of the input method in use follow the user's picks since the upgrade from
     * 0.7.3: only where they ordered otherwise before, never in a password or incognito field.
     */
    suspend fun orderNoticeDue(): Boolean

    /** It was said, and is due nowhere again. */
    suspend fun orderNoticeTold()

    /** Null with nothing typed. */
    suspend fun clearTyped(keyboard: (im: String) -> Any?): Retyping?

    suspend fun retype(typing: Retyping, keyboard: Any?): Boolean
    suspend fun moveCursor(position: Int)

    /** A tap on the code at [position]: the cursor there, and the syllable it falls in listed alone. */
    suspend fun tapCode(position: Int)

    suspend fun triggerQuickPhrase()

    /** What candidate [index] of the whole list says now, of variables; null for another. */
    suspend fun candidateNow(index: Int): String?

    /** Null for ＋添加, or none shown. */
    suspend fun quickPhraseAt(index: Int): QuickPhraseBook.Found?

    /** The folders 快速输入's open list can be viewed by ("" 未分类): none where its entries are all in one. */
    suspend fun quickListFolders(): List<String>

    /** The candidates of 快速输入's open list whose entries are in [folder], ＋添加 last. */
    suspend fun quickListRows(folder: String): List<Int>

    /** The folder 快速输入's open list shows (null 全部): its ＋添加 adds there, as the settings page's ＋ does. */
    suspend fun quickListShown(folder: String?)
    suspend fun triggerUnicode()

    suspend fun focus(focus: Boolean = true)
    suspend fun focusOutIn()
    suspend fun activate(uid: Int, pkgName: String)
    suspend fun deactivate(uid: Int)
    suspend fun setCapFlags(flags: CapabilityFlags)

    suspend fun statusArea(): List<StatusEntry>

    suspend fun activateAction(id: Int)

    suspend fun getCandidates(offset: Int, limit: Int): Array<CandidateWord>

    suspend fun getCandidateActions(idx: Int): Array<CandidateAction>

    /** Does nothing once candidate [idx] no longer shows [text]: see [select]. */
    suspend fun triggerCandidateAction(idx: Int, actionIdx: Int, text: String)

    suspend fun setCandidatePagingMode(mode: Int)
    suspend fun offsetCandidatePage(delta: Int)

    /** For a cursor moved other than by typing; told "" where [learning] is off. The rest as Action.Context has them. */
    suspend fun engineContext(
        before: String,
        learning: Boolean = true,
        cleared: Boolean = false,
        started: Boolean = false,
        after: String? = null,
        selected: Boolean = false,
        said: Boolean = false,
    )

    /** False where handwriting cannot load or the input method writes on no keys. */
    suspend fun offerInk(reading: InkReading, piece: Int): Boolean

    /** False where the input method does not glide, cannot load or cannot read the path. */
    suspend fun offerGlide(glide: Glide): Boolean

    suspend fun tableKeys(im: String): Set<Char>

    /** The keyboard a 码表 is typed on changed ([EngineState.tableBoard]): what its keys show, asked anew. */
    suspend fun tableShown()
}

interface InputMethodsApi {

    suspend fun availableIme(): Array<InputMethodEntry>
    suspend fun enabledIme(): Array<InputMethodEntry>

    suspend fun setEnabledIme(array: Array<String>)

    suspend fun toggleIme()
    suspend fun activateIme(ime: String)

    /** [ime] made the default and saved, as [enumerateIme] does; [activateIme] keeps it to this field. */
    suspend fun switchIme(ime: String)
    suspend fun enumerateIme(forward: Boolean = true)

    suspend fun currentIme(): InputMethodEntry
}

/** Options are keyed by path (`Fuzzy/Name`), valued as fcitx's INI writes them. */
interface EngineSettingsApi {

    /** Null for an input method with none. */
    suspend fun imOptions(im: String): Map<String, String>?

    /** Only those given are set, so a page never writes back what another changed. */
    suspend fun setImOptions(im: String, values: Map<String, String>)
}

/** Read only: no page edits it any more. */
interface PunctuationApi {

    suspend fun punctuationMap(lang: String): List<PunctuationMapEntry>
}

interface LexiconApi {

    suspend fun reloadEngine()

    suspend fun userWords(): List<UserWord>

    suspend fun userWords(kind: UserWord.Kind): List<UserWord>

    suspend fun userWordCounts(): Map<UserWord.Kind, Int>

    suspend fun sameCodes(texts: List<String>, ims: List<String>): Map<String, List<Pair<String, String>>>

    suspend fun wordBoundaries(texts: List<String>): Map<String, IntArray>

    suspend fun logProbs(texts: List<String>): FloatArray

    suspend fun voiceHomophones(words: List<UserWord>): VoiceHomophones

    suspend fun voicePick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String

    /**
     * [homophones] as the voice talk takes them; null where the engine is not Rust's (the library did not load: its stand-in; a test's fake), the talk then putting none in.
     * No default body: a delegating class an incremental build left unrecompiled then fails with
     * `AbstractMethodError` instead of silently answering the default null.
     */
    suspend fun voiceSet(homophones: VoiceHomophones): RsVoiceSet?

    suspend fun voiceStretches(texts: List<String>)

    suspend fun rareHeld(texts: Collection<String>, keep: Boolean = false): Set<String>

    suspend fun voiceAlike(text: String): List<String>

    suspend fun rareGrid(): RareGrid?

    suspend fun pinyinOf(text: String): String?

    suspend fun pinyinsOf(texts: List<String>): Map<String, String?>

    /** Each character's readings as syllable ids, a traditional one's its simplified one's; read-only and shared: searched off the fcitx thread. */
    suspend fun charSyllables(): Map<Int, IntArray>

    /** Null if candidate [index] no longer shows [text], or has no Han character, or the input method is not the engine's. */
    suspend fun candidateCard(index: Int, text: String, paged: Boolean): CandidateCard?

    suspend fun charCardOf(char: String, reading: CardReading?): CharCard?

    /** False if it does not read so. */
    suspend fun addUserWord(text: String, pinyin: String): Boolean

    suspend fun voiceSaid(text: String, before: String?, hinted: Boolean)

    suspend fun voicePutIn(text: String): VoiceEdits.Reply

    suspend fun voiceConfirm(before: String?, after: String?): VoiceEdits.Ask?

    suspend fun voiceEditsEnd()

    suspend fun voiceRemember(ask: VoiceEdits.Ask): Boolean

    suspend fun voiceForget(ask: VoiceEdits.Ask)

    /** False if it does not read so. */
    suspend fun blockUserWord(text: String, pinyin: String): Boolean

    suspend fun removeUserWords(words: List<UserWord>)

    suspend fun englishWords(): List<UserWord>

    suspend fun addEnglishWord(text: String): Boolean

    /** [lines] are read on fcitx's thread: give a local file, not a provider's stream, whose slowness would hold up the keyboard. */
    suspend fun importUserWords(lines: Sequence<String>, fileName: String): ImportLayer.Imported

    suspend fun importBatches(): List<ImportLayer.Batch>

    suspend fun dropImport(batch: Int): Int?

    suspend fun restoreImport(batch: Int): Boolean
}

interface LearningApi {

    /** A long press's act leaves its list shown; one that changes what is shown otherwise has it shown anew. */
    suspend fun learning(op: LearningOp): LearningResult
}
