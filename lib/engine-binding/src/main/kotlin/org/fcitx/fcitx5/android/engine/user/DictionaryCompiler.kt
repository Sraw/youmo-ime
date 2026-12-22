/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.user

import org.fcitx.fcitx5.android.engine.rs.ffi.DictionaryBase
import org.fcitx.fcitx5.android.engine.rs.ffi.DictionaryCompile
import org.fcitx.fcitx5.android.engine.rs.ffi.Opened
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionaryCompiled
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionaryScores
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionarySources
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionaryVersion
import org.fcitx.fcitx5.android.engine.rs.ffi.dictionaryVersionNow
import java.io.File
import java.io.IOException

/** The dictionaries merged into the base, compiled into the one file the engine maps beside it. */
object DictionaryCompiler {

    /** Words of all sources at most. */
    const val MAX_WORDS = 4_000_000

    /** Bytes read of a kept dictionary's text, inflated, and of one line: the engine's own, here for a page without it. */
    const val MAX_KEPT_TEXT = 1L shl 30
    const val MAX_KEPT_LINE = 3 * 4096

    enum class Stage { READ, MERGE, WRITE }

    class Result(val words: Int, val inBase: Int, val unread: Int)

    /** A file compiled: for which sources ([stamp]) and which base [inBase] of its [words] were kept apart for. */
    class Compiled(val stamp: String, val base: String, val words: Int, val inBase: Int)

    /**
     * [sources]' lines (libime's text format) into [dest], whole or not at all; a word [base] has is kept apart. [progress]
     * is told the stage and its share, and cancels with a throw.
     *
     * @throws IOException if [dest] cannot be written or more than [MAX_WORDS] words come
     */
    fun compile(
        sources: List<Pair<String, Sequence<String>>>,
        dest: File,
        stamp: String,
        base: PinyinBase?,
        fingerprint: String,
        progress: (Stage, Float) -> Unit,
    ): Result = DictionaryCompile(sources.map { it.first }, dest.path).use { c ->
        val merging = Work { share -> if (share < 1) progress(Stage.MERGE, share) else progress(Stage.WRITE, share - 1) }
        merging.run {
            sources.forEachIndexed { i, (_, lines) ->
                for (some in lines.chunked(LINES)) {
                    c.lines(i.toUInt(), some.joinToString("\n"))
                    progress(Stage.READ, 0f)
                }
            }
            c.finish(stamp, base?.mapped, fingerprint, merging)
        }.let { Result(it.words, it.inBase, it.unread) }
    }

    // a call's worth
    private const val LINES = 2048

    /** @throws IOException if [file] is not one this build reads; [verify] reads all of it */
    fun open(file: File, verify: Boolean = true): Compiled = dictionaryCall {
        dictionaryCompiled(file.path, verify).let { Compiled(it.stamp, it.base, it.words, it.inBase) }
    }

    /** Whether [name] is a half-made compile's (`<dest>.tmp`, `.<dest>.build`): left out of backups, swept. */
    fun isWorkFile(name: String): Boolean = name.endsWith(".ymd.tmp") || name.endsWith(".ymc.tmp") || (name.startsWith(".") && name.endsWith(".build"))

    /** The format [compile] writes. */
    val version: Int get() = dictionaryVersionNow().toInt()

    /** The format [file] is in; null for none of the engine's. */
    fun versionOf(file: File): Int? = dictionaryCall { dictionaryVersion(file.path) }?.toInt()

    /** How many words each source of the compiled [file] read, by name. */
    fun sourceWords(file: File): Map<String, Int> = dictionaryCall { dictionarySources(file.path) }

    /** How [text] scores in the compiled [file], at each of its readings there: the tests' look into one. */
    fun scores(file: File, text: String): List<Float> = dictionaryScores(file.path, text)

    /** [file] as the base words are held to. @throws IOException if it is no pinyin data */
    fun base(file: Opened): PinyinBase = dictionaryCall { PinyinBase(DictionaryBase.open(file)) }
}
