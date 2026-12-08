/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.popup.PopupFocus
import org.fcitx.fcitx5.android.input.popup.PopupLayout
import org.fcitx.fcitx5.android.input.popup.PreviewLabel
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout

// A key's popups by the board crate's `popup_layout`, `popup_focus` and `preview_label` through popup_door.rs, as
// ime-core's [PopupLayout], [PopupFocus] and [PreviewLabel]. Where the library did not load no popup is drawn either.

private fun Packed.box(b: Box) = number(b.left).number(b.top).number(b.right).number(b.bottom)

/** [PopupLayout.Placed] and its [PopupFocus]; main thread only. */
class RustPlaced internal constructor(private val kept: KeyPolicyDoor.Kept, count: Int) {
    val x: Int
    val y: Int
    val rows: List<IntArray>
    val column: Int
    private val startRow: Int

    init {
        val read = kept.call(0)
        x = read?.number() ?: 0
        y = read?.number() ?: 0
        startRow = read?.number() ?: 0
        column = read?.number() ?: 0
        rows = read?.all { IntArray(number()) { number() } } ?: listOf(IntArray(count) { it })
    }

    val first: Int get() = rows[startRow][column]

    /** [PopupFocus.moveTo]; at every move of the finger. */
    fun moveTo(x: Float, y: Float): Int = kept.told(0, floats(x, y), 0, PopupFocus.CANCELLED.toLong()).toInt()
}

/** [PopupLayout.Keys]. */
@Suppress("LongParameterList")
class RustPopupKeys(outer: Box, trigger: Box, keyHeight: Int, lift: Int, private val count: Int, split: Int, inRow: Int) {
    private val keys: Packed.() -> Unit = { box(outer).box(trigger).number(keyHeight).number(lift).number(count).number(split).number(inRow) }

    val columns: Int

    val room: Int?

    init {
        val read = KeyPolicyDoor.ask(80, keys)
        columns = read?.number() ?: count
        room = read?.number()?.takeIf { it >= 0 }
    }

    /** [PopupLayout.Keys.place]. */
    fun place(keyWidth: Int, opensOn: Int) = RustPlaced(
        KeyPolicyDoor.Kept(40) {
            keys()
            number(keyWidth).number(opensOn)
        },
        count,
    )
}

object RustPopupMenu {
    /** [PopupLayout.Menu.place]. */
    @Suppress("LongParameterList")
    fun place(
        outer: Box, trigger: Box, cellWidth: Int, cellHeight: Int, count: Int, lift: Int, start: Int? = null, at: EditMenuLayout.Spot? = null, down: Boolean = false,
    ) = RustPlaced(
        KeyPolicyDoor.Kept(41) {
            box(outer).box(trigger).number(cellWidth).number(cellHeight).number(count).number(lift).number(start ?: -1)
            flag(at != null).number(at?.left ?: 0).number(at?.top ?: 0).flag(down)
        },
        count,
    )
}

/** A long press's keys as shown and typed; on any thread. */
object RustPopupItems {
    /** [PopupLayout.labels]. */
    fun labels(items: Array<String>, symbolsFrom: Int, asIs: Boolean, mapped: (String) -> String): Array<String> {
        val maps = KeyPolicyDoor.ask(83) { number(symbolsFrom).flag(asIs).texts(items.asList()) }?.all { flag() } ?: return items
        return Array(items.size) { if (maps[it]) mapped(items[it]) else items[it] }
    }

    /** [PopupLayout.typesAsKey]. */
    fun typesAsKey(item: String): Boolean = KeyPolicyDoor.ask(84) { text(item) }?.flag() == true
}

/** The preview bubble: its place and times in numbers alone, asked at every key. */
object RustPreview {
    /** [PopupLayout.previewAt], as [left] and [top] read it. */
    @Suppress("LongParameterList")
    fun at(keyLeft: Int, keyRight: Int, keyBottom: Int, width: Int, height: Int, gap: Int, keyboard: Int): Long =
        if (TouchLibrary.loaded) place(keyLeft, keyRight, keyBottom, width, height, gap, keyboard) else 0L

    fun left(at: Long): Int = at.first

    fun top(at: Long): Int = at.second

    /** [PopupLayout.previewLeft]; 0: gone now. */
    fun stays(since: Long): Long = if (TouchLibrary.loaded) rest(since) else 0L

    /** [PopupLayout.previewMoves]. */
    fun moves(since: Long, appearMs: Int?, goingMs: Int?): Boolean = TouchLibrary.loaded && moving(since, appearMs ?: -1, goingMs ?: -1)

    // a swipe's words are asked of at every move
    private var asked: Pair<String, Boolean>? = null

    /** [PreviewLabel.isWords]; main thread only. */
    fun isWords(label: String): Boolean {
        asked?.takeIf { it.first == label }?.let { return it.second }
        return (KeyPolicyDoor.ask(81) { text(label) }?.flag() == true).also { asked = label to it }
    }

    /** [PreviewLabel.fit] in [PreviewLabel.room]'s; [measure] is asked between the calls, never from inside one. */
    fun fit(label: String, size: Float, minSize: Float, keyWidth: Float, padding: Float, measure: (String, Float) -> Float): PreviewLabel.Fit {
        val widths = Packed()
        // more than a label has characters: a size of NaN is never known as asked
        repeat(MAX_WIDTHS) { known ->
            val read = KeyPolicyDoor.ask(82) {
                text(label).number(size).number(minSize).number(keyWidth).number(padding).number(known).add(widths)
            } ?: return PreviewLabel.Fit(label, size)
            val done = read.flag()
            val text = read.text()!!
            val at = read.text()!!.toFloat()
            if (done) return PreviewLabel.Fit(text, at)
            widths.text(text).number(at).number(measure(text, at))
        }
        return PreviewLabel.Fit(PreviewLabel.ELLIPSIS, minSize)
    }

    private const val MAX_WIDTHS = 64

    @JvmStatic private external fun place(keyLeft: Int, keyRight: Int, keyBottom: Int, width: Int, height: Int, gap: Int, keyboard: Int): Long
    @JvmStatic private external fun rest(since: Long): Long
    @JvmStatic private external fun moving(since: Long, appearMs: Int, goingMs: Int): Boolean
}
