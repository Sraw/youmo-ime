/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.rs.ffi.DictionaryBase
import org.fcitx.fcitx5.android.engine.rs.ffi.DictionaryException
import org.fcitx.fcitx5.android.engine.rs.ffi.DictionaryWork
import org.fcitx.fcitx5.android.engine.rs.ffi.InternalException
import org.fcitx.fcitx5.android.engine.rs.ffi.RsAnalysis
import org.fcitx.fcitx5.android.engine.rs.ffi.RsGuessed
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionaryAnalyse
import java.io.File
import java.io.IOException
import java.nio.charset.Charset
import java.util.concurrent.CancellationException

/**
 * What a text file to import is, told from all of it before a word is imported: charset, column order, pinyin
 * spelling, number kind. Anything unsure is refused with a [Reason], never imported half right (a 1.9-million-word
 * file read wrongly once cost a user their keyboard).
 */
object DictionaryFormat {

    enum class Source { RIME, PLAIN }

    enum class Order { TEXT_FIRST, PINYIN_FIRST }

    /** How the pinyin is written: `ni'hao`, `ni hao`, `nihao` (split one way only), or none. */
    enum class Reading { APOSTROPHES, SPACES, RUN_TOGETHER, NONE }

    enum class Weight { PROBABILITY, COUNT, LOG, NONE }

    enum class Reason {
        /** neither UTF-8 (or UTF-16 by BOM) nor GBK/GB18030 through the whole file */
        ENCODING,

        /** a NUL in it: a binary file, whatever it decodes as */
        BINARY,

        NO_WORDS,

        /** more than 2% of the sample in a second layout */
        MIXED,

        /** the pinyin is initials only (`nh 你好`) */
        INITIALS,

        UNREADABLE,

        MIXED_WEIGHTS,

        TOO_MANY,

        /** no pinyin on most lines: only the user dictionary takes words without it */
        NO_PINYIN,

        /** the characters lack the readings given: another encoding read as GBK (Big5 decodes so), or another romanisation */
        MISMATCH,

        /** too large for its import type or the memory converting it needs (the app's check) */
        TOO_LARGE,
    }

    sealed class Analysis

    class Refused(val reason: Reason) : Analysis()

    /** A file read as [charset]: [words] with pinyin, [textOnly] words alone or blocked (`!`), [unread] neither; [guessed]/[unguessed] of the words alone given or denied a guessed reading. */
    class Detected internal constructor(
        val charset: Charset,
        val source: Source,
        val order: Order?,
        val reading: Reading,
        val weight: Weight,
        val words: Int,
        val textOnly: Int,
        val unread: Int,
        val guessed: Int,
        val unguessed: Int,
        /** Why the base dictionary refuses it (it has no reading to guess from); null if it takes it. */
        val refusedForBase: Reason?,
    ) : Analysis()

    /**
     * What [text] is, or why refused, its words written to [lines] as `text pin'yin weight`. [guess] gives words alone
     * their readings, many at a time; what it or [progress] throws cancels, but a failed guess skips its words only.
     *
     * @throws IOException if it cannot be read
     */
    @Throws(IOException::class)
    fun analyse(
        text: File,
        lines: File,
        base: PinyinBase?,
        guess: ((List<String>) -> Map<String, String?>)?,
        progress: (Float) -> Unit,
    ): Analysis {
        val work = Work(guess, progress)
        val read = work.run { dictionaryAnalyse(text.path, lines.path, base?.mapped, guess != null, it) }
        return when (read) {
            is RsAnalysis.Refused -> Refused(Reason.valueOf(read.reason))
            is RsAnalysis.Detected -> Detected(
                Charset.forName(read.charset), Source.entries[read.source], read.order?.let { Order.entries[it] }, Reading.entries[read.reading],
                Weight.entries[read.weight], read.words, read.textOnly, read.unread, read.guessed, read.unguessed, read.refusedForBase?.let(Reason::valueOf),
            )
        }
    }
}

/** The text pack's pinyin data, which imported words are held to: mapped till closed, a replaced pack's file on the disk till then. */
class PinyinBase(internal val mapped: DictionaryBase) : AutoCloseable by mapped

/** A file whose words are more than a dictionary of its kind makes. */
class TooManyWords(cause: Throwable) : IOException(cause.message, cause)

/** The engine's calls back during a long read or compile, what they throw thrown on from [run]. */
internal class Work(private val guess: ((List<String>) -> Map<String, String?>)? = null, private val progress: (Float) -> Unit) : DictionaryWork {

    private var thrown: Throwable? = null

    @Suppress("TooGenericExceptionCaught")
    override fun went(share: Float): Boolean = try {
        progress(share)
        true
    } catch (e: Throwable) {
        thrown = e
        false
    }

    @Suppress("TooGenericExceptionCaught")
    override fun guess(texts: List<String>): RsGuessed = try {
        val readings = HashMap<String, String>()
        guess?.invoke(texts)?.forEach { (text, pinyin) -> if (pinyin != null) readings[text] = pinyin }
        RsGuessed.Read(readings)
    } catch (e: CancellationException) {
        thrown = e
        RsGuessed.Cancelled
    } catch (_: Exception) {
        RsGuessed.Failed
    }

    /** @throws IOException for what the engine could not read or write */
    fun <T> run(block: (DictionaryWork) -> T): T = dictionaryCall(thrown = { thrown }) { block(this) }
}

/**
 * [call] into the engine's dictionary doors, its errors as this side's: [thrown] by a call back before any, a panic there
 * an IOException as a file it cannot read is.
 */
internal fun <T> dictionaryCall(
    damaged: (DictionaryException) -> Exception = { IOException(it.message, it) },
    thrown: () -> Throwable? = { null },
    call: () -> T,
): T = try {
    call()
} catch (e: DictionaryException) {
    throw thrown() ?: when (e) {
        is DictionaryException.Cancelled -> CancellationException("cancelled")
        is DictionaryException.Damaged -> damaged(e)
        is DictionaryException.TooLarge -> TooManyWords(e)
        is DictionaryException.Io -> IOException(e.message, e)
    }
} catch (e: InternalException) {
    throw thrown() ?: IOException(e.message, e)
}
