/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.input.UndoChipPlacement.Box
import org.fcitx.fcitx5.android.input.motion.Motion
import org.fcitx.fcitx5.android.input.popup.PopupFocus
import org.fcitx.fcitx5.android.input.popup.PreviewLabel
import org.fcitx.fcitx5.android.input.shortcut.EditMenuLayout
import org.fcitx.fcitx5.android.scene.engine.PopupMotion

// A key's popups by the board crate's `popup_layout`, `popup_focus` and `preview_label` through popup_door.rs.
// Where the library did not load no popup is drawn either.

private fun Packed.box(b: Box) = number(b.left).number(b.top).number(b.right).number(b.bottom)

/** A popup placed, and the key in focus; main thread only. */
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

    /** At every move of the finger. */
    fun moveTo(x: Float, y: Float): Int = kept.told(0, floats(x, y), 0, PopupFocus.CANCELLED.toLong()).toInt()
}

/** [pencil]: with the one that edits the list, where there is room for it. [centred]: the same left to right on every screen. */
@Suppress("LongParameterList")
class RustPopupKeys(outer: Box, trigger: Box, keyHeight: Int, lift: Int, private val count: Int, split: Int, inRow: Int, pencil: Boolean = false, centred: Boolean = false) {
    private val keys: Packed.() -> Unit = { box(outer).box(trigger).number(keyHeight).number(lift).number(count).number(split).number(inRow).flag(pencil).flag(centred) }

    val columns: Int

    val room: Int?

    init {
        val read = KeyPolicyDoor.ask(80, keys)
        columns = read?.number() ?: count
        room = read?.number()?.takeIf { it >= 0 }
    }

    fun place(keyWidth: Int, opensOn: Int) = RustPlaced(
        KeyPolicyDoor.Kept(40) {
            keys()
            number(keyWidth).number(opensOn)
        },
        count,
    )
}

object RustPopupMenu {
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
    fun labels(items: Array<String>, symbolsFrom: Int, asIs: Boolean, mapped: (String) -> String): Array<String> {
        val maps = KeyPolicyDoor.ask(83) { number(symbolsFrom).flag(asIs).texts(items.asList()) }?.all { flag() } ?: return items
        return Array(items.size) { if (maps[it]) mapped(items[it]) else items[it] }
    }

    fun typesAsKey(item: String): Boolean = KeyPolicyDoor.ask(84) { text(item) }?.flag() == true
}

/** How a popup comes and goes (the board crate's `popup_motion`); asked of a theme that moves it, and of a long press's keys and menus. */
object RustPopupMotion {
    /** Coming: faded in, from [scale] of its size and [riseDp] below its place; going: faded out alone. [curve]: a cubic Bézier's two points. */
    class Move(val ms: Long, val scale: Float, val riseDp: Float, val curve: FloatArray)

    /** Null: at once. */
    class Moves(val coming: Move?, val going: Move?)

    /** [widget]: the theme's name of it, `preview` one [since] ms after the last; [motion]: the theme's, null where nothing of a theme's moves now. */
    fun shown(widget: String, motion: PopupMotion?, since: Long, settings: Motion.Settings): Moves {
        val told = KeyPolicyDoor.ask(OP) {
            text(widget)
            val (appear, going) = motion?.appear to motion?.going
            text(appear?.kind)
            if (appear != null) number(appear.ms)
            text(going?.easing)
            if (going != null) number(going.ms)
            number(since).number(settings.systemScale).flag(settings.disabled)
        } ?: return Moves(null, null)
        return Moves(told.move(), told.move())
    }

    private fun Packed.Reader.move(): Move? {
        if (!flag()) return null
        val ms = number().toLong()
        val f = FloatArray(FIGURES) { text()!!.toFloat() }
        return Move(ms, f[0], f[1], f.copyOfRange(2, FIGURES))
    }

    private const val OP = 91
    private const val FIGURES = 6
}

/** The preview bubble: its place and times in numbers alone, asked at every key. */
object RustPreview {
    /** As [left] and [top] read it. */
    @Suppress("LongParameterList")
    fun at(keyLeft: Int, keyRight: Int, keyBottom: Int, width: Int, height: Int, gap: Int, keyboard: Int): Long =
        if (TouchLibrary.loaded) place(keyLeft, keyRight, keyBottom, width, height, gap, keyboard) else 0L

    fun left(at: Long): Int = at.first

    fun top(at: Long): Int = at.second

    /** 0: gone now. */
    fun stays(since: Long): Long = if (TouchLibrary.loaded) rest(since) else 0L

    // a swipe's words are asked of at every move
    private var asked: Pair<String, Boolean>? = null

    /** Main thread only. */
    fun isWords(label: String): Boolean {
        asked?.takeIf { it.first == label }?.let { return it.second }
        return (KeyPolicyDoor.ask(81) { text(label) }?.flag() == true).also { asked = label to it }
    }

    /** [measure] is asked between the calls, never from inside one. */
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
}
