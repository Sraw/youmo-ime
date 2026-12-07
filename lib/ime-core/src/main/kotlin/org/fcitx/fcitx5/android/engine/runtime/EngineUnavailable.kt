/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

import org.fcitx.fcitx5.android.engine.glide.Glide
import org.fcitx.fcitx5.android.engine.handwriting.HandwritingSession
import org.fcitx.fcitx5.android.engine.learn.control.BackupOp
import org.fcitx.fcitx5.android.engine.learn.control.BackupResult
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
import java.io.IOException

/** No engine to answer: its library did not load, or it broke opening. The message is the log's; the host says why by the type. */
open class EngineUnavailableException(cause: Throwable?) : IOException("no input engine: $cause", cause)

/** The engine broke opening and the host is restarting to make another: only this key is lost, nothing said. */
class EngineRemaking(cause: Throwable?) : EngineUnavailableException(cause)

/**
 * The engine a host has when none could be made ([cause]). The doors that need no data answer as an engine without
 * any would (nothing to show, settings held); those of the user's words and of typing throw
 * [EngineUnavailableException], which the host's latches and pages catch: an empty list there would be a lie.
 */
class EngineUnavailable(val cause: Throwable) : EngineDoors {
    private fun none(): Nothing = throw EngineUnavailableException(cause)

    override fun onEvent(im: String, event: Int, arg: Int, learning: Boolean, payload: Action?): Snapshot = none()

    override fun candidates(im: String, from: Int, count: Int): List<Choice> = none()

    override fun offers(im: String, index: Int): Set<Offer> = none()

    override var settings: EngineSettings = EngineSettings()

    override var useHabits: Boolean = true

    override fun learning(
        im: String?,
        op: LearningOp,
        shown: (String) -> String,
        act: ((event: Int, index: Int, text: String) -> Boolean)?,
    ): LearningResult = when (op) {
        is BackupOp.SetAuto -> BackupResult()
        is LearningOp.UseHabits -> {
            useHabits = op.on
            LearningResult.Done()
        }
        else -> LearningResult.Unavailable
    }

    override fun context(
        im: String,
        before: String,
        learning: Boolean,
        cleared: Boolean,
        started: Boolean,
        after: String?,
        selected: Boolean,
        said: Boolean,
    ): Boolean = false

    override fun make(im: String) = none()

    override fun ink(ink: Action.Ink, shown: Boolean, im: String) = none()

    override fun inkSent(ink: Action.Ink, im: String) = none()

    override fun glide(im: String, glide: Glide): Action.Glide? = none()

    override val inkEnded: Int get() = HandwritingSession.NO_PIECE

    override fun tableKeyboard(im: String): TableKeyboard? = null

    override fun tableKeys(im: String): Set<Char> = emptySet()

    override fun withheld(text: String): Boolean = false

    override fun withheldOf(texts: List<String>): BooleanArray = BooleanArray(texts.size)

    override fun userWords(): List<UserWord> = none()

    override fun userWords(kind: UserWord.Kind): List<UserWord> = none()

    override fun userWordCounts(): Map<UserWord.Kind, Int> = none()

    override fun sameCodes(texts: Collection<String>, ims: Collection<String>): Map<String, List<Pair<String, String>>> = none()

    override fun addWord(text: String, pinyin: String): Boolean = none()

    override fun blockWord(text: String, pinyin: String): Boolean = none()

    override fun removeWords(words: Collection<UserWord>) = none()

    override fun pinyinOf(text: String): String? = none()

    override fun pinyinsOf(texts: Collection<String>): Map<String, String?> = none()

    override fun charSyllables(): Map<Int, IntArray> = none()

    override fun card(im: String, index: Int, text: String, paged: Boolean, shown: (String) -> String): CandidateCard? = none()

    override fun charCardOf(char: String, reading: CardReading?): CharCard? = none()

    override fun wordBoundaries(texts: Collection<String>): Map<String, IntArray> = none()

    override fun logProbs(texts: List<String>): FloatArray = none()

    override fun voiceHomophones(words: List<UserWord>): VoiceHomophones = none()

    override fun voicePick(homophones: VoiceHomophones, text: String, before: String, blocked: List<String>): String = none()

    override fun voiceStretches(texts: List<String>) = Unit

    override fun voiceAlike(text: String): List<String> = none()

    override fun voiceSaid(text: String, before: String?, hinted: Boolean) = Unit

    override fun voicePutIn(text: String): VoiceEdits.Reply = VoiceEdits.Reply(open = false, ask = null)

    override fun voiceConfirm(before: String?, after: String?): VoiceEdits.Ask? = null

    override fun voiceEditsEnd() = Unit

    override fun voiceRemember(ask: VoiceEdits.Ask): Boolean = none()

    override fun voiceForget(ask: VoiceEdits.Ask) = none()

    override fun rareHeld(texts: Collection<String>, keep: Boolean): Set<String> = none()

    override fun rareGrid(): RareGrid? = none()

    override fun englishWords(): List<UserWord> = none()

    override fun addEnglishWord(text: String): Boolean = none()

    override fun forgetEnglishWords(texts: Collection<String>) = none()

    override fun restoreEnglishCorrection(texts: Collection<String>) = none()

    override fun importWords(lines: Sequence<String>, file: String): Engines.Imported = none()

    override fun importBatches(): List<ImportLayer.Batch> = none()

    override fun dropImport(batch: Int): Int? = none()

    override fun restoreImport(batch: Int): Boolean = none()

    override fun importedWords(batch: Int?): List<ImportLayer.Word> = none()

    override fun exportWords(): List<String> = none()

    override fun reload() = Unit

    override fun close() = Unit

    override fun awaitWrites(timeoutMillis: Long): Boolean = true
}
