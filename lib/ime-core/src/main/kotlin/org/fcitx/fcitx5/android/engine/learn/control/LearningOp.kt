/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn.control

import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.engine.learn.Code
import org.fcitx.fcitx5.android.engine.learn.Tier

/** What the user asks of the learning, through one call (`HostApi.learning`) so the API and its fakes stay small. */
sealed class LearningOp {
    /** A long press on candidate [index]; [text] as shown: if the list changed, the op does nothing ([LearningResult.Unavailable]). */
    sealed class OnCandidate : LearningOp() {
        abstract val index: Int
        abstract val text: String

        /** Another [index] or [text] (the engine's text of one the host shows converted: 繁體). */
        abstract fun at(index: Int, text: String = this.text): OnCandidate
    }

    /** [op] with its index counted from the shown page's first candidate (a hardware keyboard's paged list). */
    data class OnPage(val op: OnCandidate) : LearningOp()

    data class Menu(override val index: Int, override val text: String) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** 删除 (the user's own words) or 忘掉学到的 (the dictionary's): forgets everything learned of the text. */
    data class Delete(override val index: Int, override val text: String) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** 屏蔽, after confirming [LearningResult.Menu.scope]. */
    data class Block(override val index: Int, override val text: String) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** 固定首位 under the typed keys, replacing any pin. */
    data class Pin(override val index: Int, override val text: String) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** 取消固定, also 从自定义短语中删除: the candidate's kind tells the engine which. */
    data class Unpin(override val index: Int, override val text: String) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** 往后排 under the typed keys, or ([on] false) 取消往后排. */
    data class Demote(override val index: Int, override val text: String, val on: Boolean = true) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** 不再联想. */
    data class NoPredict(override val index: Int, override val text: String) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** 复制给开发者: the candidates of these keys with tiers and uses, no preceding text. */
    data class Report(override val index: Int, override val text: String) : OnCandidate() {
        override fun at(index: Int, text: String) = copy(index = index, text = text)
    }

    /** The chip's 撤销 of [LearningResult.Done.undo]. */
    data class Undo(val token: Long) : LearningOp()

    /** That undo is no longer offered: what it would take back need not be held. */
    data class UndoGone(val token: Long) : LearningOp()

    /** 「用我的输入习惯」 on or off: sessions are rebuilt. */
    data class UseHabits(val on: Boolean) : LearningOp()

    /** 清掉最近. */
    data class ClearRecent(val span: Span) : LearningOp()

    /** [minutes], or since local midnight for [TODAY]. */
    enum class Span(val minutes: Int) {
        TEN_MINUTES(10),
        HOUR(60),
        TODAY(-1),
    }

    /** 清空学到的; [all] 「全部清空」: back to as installed, added and blocked words too. */
    data class ClearLearned(val all: Boolean) : LearningOp()

    /** The counts the clear confirmation and lexicon page show. */
    data object Overview : LearningOp()

    /** Whether learning is saving to disk now (no counting), asked each time the ⋯ panel opens. */
    data object Saving : LearningOp()

    /** A lexicon page list: pins, predictions off, a table's per-code blocks. */
    data class ListItems(val what: Listed) : LearningOp()

    /** 一起删掉 on the lexicon page: added words deleted, learned ones forgotten, blocked ones shown again; undoable. */
    data class RemoveWords(val words: List<UserWord>) : LearningOp()

    /** English words forgotten: uses, pairs, whether added or never corrected; undoable. */
    data class ForgetEnglish(val texts: List<String>) : LearningOp()

    /**
     * 编辑 of a listed [word]: [LearningResult.Unavailable] where [text] [pinyin] does not read, [LearningResult.Failed] where
     * the disk refused it; either way the word is as it was.
     */
    data class EditWord(val word: UserWord, val text: String, val pinyin: String) : LearningOp()

    /** 恢复 English correction of [texts], uses kept. */
    data class RestoreCorrection(val texts: List<String>) : LearningOp()

    /** 「以后总是换」 of an added word on or off. */
    data class VoiceAlways(val text: String, val on: Boolean) : LearningOp()

    /** Removes [items] from their [ListItems] list. */
    data class RemoveItems(val items: List<ListedItem>) : LearningOp()

    enum class Listed { PINS, NO_PREDICT, TABLE_BLOCKS, DEMOTED }
}

sealed class LearningResult {
    /** Nothing done: no engine yet, the list changed, nothing learned there, or nowhere to keep it (direct boot). */
    data object Unavailable : LearningResult()

    /** [undo] names it for [LearningOp.Undo]; [NO_UNDO] for none. */
    data class Done(val undo: Long = NO_UNDO) : LearningResult()

    /** A long-press menu: [kind] names the delete (删除 or 忘掉学到的), [items] in order, [why] the reason, [scope] where a block reaches. */
    data class Menu(val text: String, val kind: WordKind, val items: List<MenuItem>, val why: Why?, val scope: BlockScope) : LearningResult()

    data class Text(val text: String) : LearningResult()

    /** The disk failed: nothing done. */
    data object Failed : LearningResult()

    /** Learned since [fromMinute] (epoch minutes; [ALL] for everything) is gone. */
    data class Cleared(val fromMinute: Int) : LearningResult()

    data class Overview(
        val mine: Int,
        val added: Int,
        val pinned: Int,
        val blocked: Int,
        val noPredict: Int,
        val habits: Boolean,
        val saving: Boolean = true,
        val demoted: Int = 0,
    ) : LearningResult()

    /** [rewrites] false: no clear, restore or undo till a restart, so a failure says to restart only then. [whole] false: the disk refused some of what was learned since. [refused]: the changes it has not taken so far. */
    data class Saving(val saving: Boolean, val rewrites: Boolean = true, val whole: Boolean = true, val refused: Int = 0) : LearningResult()

    data class Listed(val items: List<ListedItem>) : LearningResult()

    companion object {
        const val NO_UNDO = 0L
        const val ALL = Int.MIN_VALUE
    }
}

/** What a word is to the user, which names what deleting it does. */
enum class WordKind {
    DICTIONARY,

    MINE,

    ADDED,

    IMPORTED,
}

enum class MenuItem { DELETE, BLOCK, PIN, UNPIN, DEMOTE, UNDEMOTE, DELETE_PHRASE, DELETE_COMMON_WORD, NO_PREDICT, WHY }

enum class BlockScope {
    EVERYWHERE,

    /** A table's candidate: blocked under the typed code alone. */
    UNDER_CODE,
}

/**
 * Why a candidate is where it is: its [tier] (null: unknown), [uses] under [code] in the last 30 typing days; for a whole phrase's rest, [whole] and its whole commits;
 * [remembered] a table's word the user had it remember under [code]; [long] a sentence of the user's dictionary the input reads the start of;
 * [demoted] put past the first page there by the user (往后排).
 */
data class Why(
    val tier: Tier?,
    val uses: Int = 0,
    val code: Code? = null,
    val whole: String = "",
    val remembered: Boolean = false,
    val long: Boolean = false,
    val demoted: Boolean = false,
)

/** A pin ([code], word), a word [blocked] under a table's [code] or [demoted] under a [code], or a prediction off after [prev]. */
data class ListedItem(val code: Code?, val prev: String, val text: String, val reading: String = "", val blocked: Boolean = false, val demoted: Boolean = false)
