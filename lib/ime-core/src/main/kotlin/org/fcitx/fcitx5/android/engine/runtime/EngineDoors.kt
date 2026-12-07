/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.learn.control.LearningOp
import org.fcitx.fcitx5.android.engine.learn.control.LearningResult
import org.fcitx.fcitx5.android.engine.reading.CandidateCard
import org.fcitx.fcitx5.android.engine.reading.CardReading
import org.fcitx.fcitx5.android.engine.reading.CharCard
import org.fcitx.fcitx5.android.engine.session.Action
import org.fcitx.fcitx5.android.engine.session.Choice
import org.fcitx.fcitx5.android.engine.session.Offer
import org.fcitx.fcitx5.android.engine.session.Snapshot
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.engine.user.RareGrid
import org.fcitx.fcitx5.android.input.voice.VoiceEdits
import org.fcitx.fcitx5.android.input.voice.VoiceHomophones
import java.io.Closeable

/**
 * All of an engine the app reaches, wider than the typing door ([org.fcitx.fcitx5.android.host.EngineHost]): what
 * [Engines] and the Rust engine's binding both answer, documented on [Engines]. Every call on the fcitx thread; the
 * values handed back ([VoiceHomophones], [RareGrid]) are read on any.
 */
interface EngineDoors : Closeable {
    /** It broke opening: every door fails after, so the host makes another. Read on any thread. */
    val broken: Boolean get() = false

    fun onEvent(im: String, event: Int, arg: Int, learning: Boolean = true, payload: Action? = null): Snapshot

    fun candidates(im: String, from: Int, count: Int): List<Choice>

    fun offers(im: String, index: Int): Set<Offer>

    var settings: EngineSettings

    var useHabits: Boolean

    /** [act] null: the engine presses the candidate itself. */
    fun learning(
        im: String?,
        op: LearningOp,
        shown: (String) -> String = { it },
        act: ((event: Int, index: Int, text: String) -> Boolean)? = null,
    ): LearningResult

    fun context(
        im: String,
        before: String,
        learning: Boolean = true,
        cleared: Boolean = false,
        started: Boolean = false,
        after: String? = null,
        selected: Boolean = false,
        said: Boolean = false,
    ): Boolean

    fun make(im: String)

    fun ink(ink: Action.Ink, shown: Boolean, im: String)

    fun inkSent(ink: Action.Ink, im: String)

    fun glide(im: String, glide: Glide): Action.Glide?

    val inkEnded: Int

    fun tableKeyboard(im: String): TableKeyboard?

    fun tableKeys(im: String): Set<Char>

    fun withheld(text: String): Boolean

    /** [withheld] of each of [texts]: one call where a door costs (繁體 asks a page's forms at once). */
    fun withheldOf(texts: List<String>): BooleanArray = BooleanArray(texts.size) { withheld(texts[it]) }

    fun userWords(): List<UserWord>

    fun userWords(kind: UserWord.Kind): List<UserWord>

    fun userWordCounts(): Map<UserWord.Kind, Int>

    fun sameCodes(texts: Collection<String>, ims: Collection<String>): Map<String, List<Pair<String, String>>>

    fun addWord(text: String, pinyin: String): Boolean

    fun blockWord(text: String, pinyin: String): Boolean

    fun removeWords(words: Collection<UserWord>)

    fun pinyinOf(text: String): String?

    fun pinyinsOf(texts: Collection<String>): Map<String, String?>

    fun charSyllables(): Map<Int, IntArray>

    fun card(im: String, index: Int, text: String, paged: Boolean = false, shown: (String) -> String = { it }): CandidateCard?

    fun charCardOf(char: String, reading: CardReading?): CharCard?

    fun wordBoundaries(texts: Collection<String>): Map<String, IntArray>

    fun logProbs(texts: List<String>): FloatArray

    fun voiceHomophones(words: List<UserWord>): VoiceHomophones

    fun voicePick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String

    fun voiceStretches(texts: List<String>)

    fun voiceAlike(text: String): List<String>

    fun voiceSaid(text: String, before: String?, hinted: Boolean)

    fun voicePutIn(text: String): VoiceEdits.Reply

    fun voiceConfirm(before: String?, after: String?): VoiceEdits.Ask?

    fun voiceEditsEnd()

    fun voiceRemember(ask: VoiceEdits.Ask): Boolean

    fun voiceForget(ask: VoiceEdits.Ask)

    fun rareHeld(texts: Collection<String>, keep: Boolean = false): Set<String>

    fun rareGrid(): RareGrid?

    fun englishWords(): List<UserWord>

    fun addEnglishWord(text: String): Boolean

    fun forgetEnglishWords(texts: Collection<String>)

    /** 恢复纠正 of English words the user kept from correction: corrected again, counts kept. */
    fun restoreEnglishCorrection(texts: Collection<String>)

    fun importWords(lines: Sequence<String>, file: String = ""): Engines.Imported

    fun importBatches(): List<ImportLayer.Batch>

    fun dropImport(batch: Int): Int?

    fun restoreImport(batch: Int): Boolean

    /** Words only imported, of [batch] if given (来自导入), in import order. */
    fun importedWords(batch: Int? = null): List<ImportLayer.Word>

    /** The user's words as a word list exports them: added, learned with `~` and a count, blocked with `!`. */
    fun exportWords(): List<String>

    fun reload()

    /**
     * After [close]: waits up to [timeoutMillis] for this engine's writes of the user's data still running (log
     * compactions, backups); false if they outlast it. Other background work (warm-ups, reads ahead) is not waited for:
     * it writes nothing another engine reads.
     */
    fun awaitWrites(timeoutMillis: Long): Boolean
}
