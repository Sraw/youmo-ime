/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.session.WordOffer
import org.fcitx.fcitx5.android.input.NoticeState
import org.fcitx.fcitx5.android.input.UndoChipPlacement
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.UndoChipPlacement.Place
import org.fcitx.fcitx5.android.input.WordOfferGate
import org.fcitx.fcitx5.android.input.preedit.CodeRow
import org.fcitx.fcitx5.android.input.preedit.CodeStripPlacement
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout

// Each of these is kept or worked out by the board crate (`notice`, `word_offer`, `notice_place`, `code_row`, `finger_menu`)
// through [KeyPolicyDoor]; main thread only. The ops are notice_door.rs's.

/** [NoticeState]; the acts to undo stay here. Where the library did not load a notice is said and goes, its undo at once. */
class RustNoticeState<U : Any> {
    private val kept = KeyPolicyDoor.Kept(30)

    private var last = 0L
    private var pending: U? = null

    private fun taken(): U? = pending.also { pending = null }

    val holdsUndo: Boolean get() = kept.tell(8) == 1L

    fun show(undo: U?, steady: Boolean, hidden: Boolean = false, ms: Long? = null): NoticeState.Shown<U> {
        val was = taken()
        val told = kept.tell(0, if (undo == null) 0 else ++last, bits(steady, hidden)) ?: return NoticeState.Shown(undo, ms ?: NoticeState.SAID_MS)
        pending = undo
        return NoticeState.Shown(was.takeIf { told and 1 == 1L }, ms ?: (told shr 1))
    }

    fun typed(): Boolean = kept.tell(1) != 0L

    fun dismiss(): U? = if (kept.tell(2) == 1L) taken() else null

    fun cover(): NoticeState.Cover = NoticeState.Cover.entries[(kept.tell(3) ?: 0).toInt()]

    fun uncover(): Boolean = kept.tell(4) == 1L

    fun gone() {
        kept.tell(5)
    }

    fun choose(): Boolean = kept.tell(6) == 1L

    fun undo(undo: U): Boolean {
        if (kept.tell(7, if (undo === pending) last else 0) != 1L) return false
        pending = null
        return true
    }
}

/** [WordOfferGate]; none offered where the library did not load. */
class RustWordOfferGate {
    private val kept = KeyPolicyDoor.Kept(31)

    private var offer: WordOffer? = null

    fun offered(offer: WordOffer?): Boolean {
        this.offer = offer
        if (offer == null) return kept.tell(0) == 1L
        return kept.call(0) { number(offer.id).texts(offer.words.map { it.text }) }?.flag() == true
    }

    fun down() {
        kept.tell(1)
    }

    fun up(): Boolean = kept.tell(2) == 1L

    fun released(): Boolean = kept.tell(3) == 1L

    fun noticed() {
        kept.tell(4)
    }

    fun hidden() {
        kept.tell(5)
    }

    fun shown(id: Int, now: Long) {
        kept.tell(6, id.toLong(), now)
    }

    fun seen(now: Long): Int? = kept.tell(7, now)?.takeIf { it != Long.MIN_VALUE }?.toInt()

    fun due(noticeShown: Boolean, touchExploring: Boolean, letters: Boolean, before: () -> CharSequence?): WordOfferGate.Due? {
        val ready = kept.tell(8, bits(noticeShown, touchExploring, letters)) == 1L
        val o = offer?.takeIf { ready } ?: return null
        val read = before() ?: return null
        val words = kept.call(1) { text(read.toString()) }?.all { number() }.orEmpty()
        return if (words.isEmpty()) null else WordOfferGate.Due(o.id, words.map { IndexedValue(it, o.words[it]) })
    }
}

/**
 * Told of only while a notice is up (`shown`): every key changes the two preedits, and with none up there is
 * none to put away. What is typed puts a notice away where the library did not load.
 */
class RustChipTyping {
    private val kept = KeyPolicyDoor.Kept(32)

    // as they are when the next notice comes up
    private var editor = ""
    private var bar = ""

    fun chipShown() {
        kept.call(2) { text(editor).text(bar) }
    }

    /** False where none is [shown]. */
    fun editorPreedit(text: String, shown: Boolean): Boolean {
        editor = text
        return shown && kept.call(0) { text(text) }?.flag() != false
    }

    /** False where none is [shown]. */
    fun barPreedit(text: String, shown: Boolean): Boolean {
        bar = text
        return shown && kept.call(1) { text(text) }?.flag() != false
    }

    /** False where none is [shown]. */
    fun typed(shown: Boolean): Boolean = shown && kept.tell(0) != 0L

    /** False where none is [shown]. */
    fun key(up: Boolean, shown: Boolean): Boolean = shown && kept.tell(1, up)?.let { it == 1L } ?: !up
}

internal fun bits(a: Boolean, b: Boolean, c: Boolean = false): Long = (if (a) 1L else 0L) or (if (b) 2L else 0L) or (if (c) 4L else 0L)

internal fun figure(on: Boolean): Double = if (on) 1.0 else 0.0

/** Where the keyboard's notice, its code strip and the menus picked by a finger's travel go. At the window's corner where the library did not load. */
object RustNoticePlace {
    private val SLIDES = UndoChipPlacement.Slide.entries

    private fun place(told: DoubleArray?) =
        if (told == null) Place(0, 0, UndoChipPlacement.Slide.Up) else Place(told[0].toInt(), told[1].toInt(), SLIDES[told[2].toInt()])

    fun floating(screen: Box, keyboard: Box, width: Int, height: Int, gap: Int, strip: Box?): Place {
        val s = strip ?: Box(0, 0, 0, 0)
        return place(
            KeyPolicyDoor.figures(
                0, screen.left.toDouble(), screen.top.toDouble(), screen.right.toDouble(), screen.bottom.toDouble(),
                keyboard.left.toDouble(), keyboard.top.toDouble(), keyboard.right.toDouble(), keyboard.bottom.toDouble(),
                width.toDouble(), height.toDouble(), gap.toDouble(),
                figure(strip != null), s.left.toDouble(), s.top.toDouble(), s.right.toDouble(), s.bottom.toDouble(),
            )
        )
    }

    @Suppress("LongParameterList")
    fun docked(
        windowWidth: Int, chipWidth: Int, candidates: Boolean, barTop: Int, aboveTop: Int, chipHeight: Int, gap: Int,
        belowBottom: Int? = null, bottomLimit: Int = Int.MAX_VALUE, stripTop: Int? = null,
    ): Place = place(
        KeyPolicyDoor.figures(
            1, chipWidth.toDouble(), chipHeight.toDouble(), gap.toDouble(), windowWidth.toDouble(), figure(candidates), barTop.toDouble(),
            aboveTop.toDouble(), belowBottom?.toDouble() ?: Double.NaN, bottomLimit.toDouble(), stripTop?.toDouble() ?: Double.NaN,
        )
    )

    fun strip(board: Box, room: Box, width: Int, height: Int): CodeStripPlacement.Place = KeyPolicyDoor.figures(
        2, board.left.toDouble(), board.top.toDouble(), board.right.toDouble(), board.bottom.toDouble(),
        room.left.toDouble(), room.top.toDouble(), room.right.toDouble(), room.bottom.toDouble(), width.toDouble(), height.toDouble(),
    )?.let { CodeStripPlacement.Place(it[0].toInt(), it[1].toInt(), it[2] != 0.0) } ?: CodeStripPlacement.Place(board.left, board.top, below = false)

    /** The strip's top with the input method's label alone in it, off the [notice] up: past it where the usual place, [at], meets it; null for no room. */
    @Suppress("LongParameterList")
    fun labelTop(at: CodeStripPlacement.Place, width: Int, height: Int, notice: Box, gap: Int, room: Box): Int? {
        val told = KeyPolicyDoor.figures(
            19, at.x.toDouble(), at.y.toDouble(), figure(at.below), width.toDouble(), height.toDouble(),
            notice.left.toDouble(), notice.top.toDouble(), notice.right.toDouble(), notice.bottom.toDouble(), gap.toDouble(),
            room.left.toDouble(), room.top.toDouble(), room.right.toDouble(), room.bottom.toDouble(),
        ) ?: return at.y
        return told[1].toInt().takeIf { told[0] != 0.0 }
    }

    fun stripBeside(left: Int, right: Int, petLeft: Int, petRight: Int): Pair<Int, Int> =
        KeyPolicyDoor.figures(3, left.toDouble(), right.toDouble(), petLeft.toDouble(), petRight.toDouble())
            ?.let { it[0].toInt() to it[1].toInt() } ?: (left to right)

    @Suppress("LongParameterList")
    fun fingerMenu(
        notice: Place, keyCenter: Int, cell: Int, outerLeft: Int, outerRight: Int, roomTop: Int, barMiddle: Int, count: Int, start: Int,
    ): EditMenuLayout.Spot = KeyPolicyDoor.figures(
        4, notice.left.toDouble(), notice.top.toDouble(), notice.slide.ordinal.toDouble(), keyCenter.toDouble(), cell.toDouble(),
        outerLeft.toDouble(), outerRight.toDouble(), count.toDouble(), start.toDouble(), roomTop.toDouble(), barMiddle.toDouble(),
    )?.let { EditMenuLayout.Spot(it[0].toInt(), it[1].toInt()) } ?: EditMenuLayout.Spot(outerLeft, roomTop)
}

/** The code typed above the bar. */
object RustCodeRow {
    /** [CodeRow.tapAt]. */
    fun tapAt(offset: Int, cursor: Int, aux: Int, preedit: String): Int =
        KeyPolicyDoor.ask(63) { number(offset).number(cursor).number(aux).text(preedit) }?.number() ?: 0

    fun scrollFor(x: Int, margin: Int, scroll: Int, seen: Int): Int? =
        KeyPolicyDoor.figures(5, x.toDouble(), margin.toDouble(), scroll.toDouble(), seen.toDouble())?.get(0)?.toInt()?.takeIf { it >= 0 }

    /** The row grown for editing: [touched] now, or [was] with the cursor amid the code ([cursor] -1: at its end). */
    fun enlarged(was: Boolean, touched: Boolean, empty: Boolean, cursor: Int): Boolean =
        KeyPolicyDoor.figures(71, was.d, touched.d, empty.d, cursor.toDouble())?.get(0) == 1.0

    /** The magnifier's text before and after the cursor at code point [cursor] of [code]. */
    fun magnified(code: String, cursor: Int): Pair<String, String> =
        KeyPolicyDoor.ask(65) { text(code).number(cursor) }?.let { (it.text() ?: "") to (it.text() ?: "") } ?: ("" to "")

    fun magnifierTop(rowTop: Int, rowBottom: Int, height: Int, gap: Int, roomTop: Int): Int =
        KeyPolicyDoor.figures(72, rowTop.toDouble(), rowBottom.toDouble(), height.toDouble(), gap.toDouble(), roomTop.toDouble())
            ?.get(0)?.toInt() ?: (rowBottom + gap)

    fun magnifierLeft(x: Int, own: Int, width: Int): Int =
        KeyPolicyDoor.figures(73, x.toDouble(), own.toDouble(), width.toDouble())?.get(0)?.toInt() ?: 0

    /** `code_row::ENLARGED_DP`, `ENLARGED_TEXT`: the row grown, its least height and its text's scale. */
    val ENLARGED_DP: Int get() = KeyPolicyDoor.figures(74, 0.0, 0.0)?.get(0)?.toInt() ?: 0
    val ENLARGED_TEXT: Float get() = KeyPolicyDoor.figures(74, 0.0, 0.0)?.get(1)?.toFloat() ?: 1f

    private val Boolean.d get() = if (this) 1.0 else 0.0
}
