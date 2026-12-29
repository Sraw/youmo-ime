/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.scene.KeyNode

/**
 * The board's `LetterBoard` through letter_door.rs: what the keys of a keyboard past the full one send, those of
 * [groups] (the layout drawn; null: none read) where it is of groups. Main thread only; nothing sent where the library
 * did not load.
 */
class RustLetterBoard(kind: ImKeyboards.Layout, semicolon: Boolean = false, multiTapMillis: Long = 0, groups: RustSceneGroups? = null) {
    sealed interface Sent {
        /** The engine's key by its character. */
        data class Key(val code: Int) : Sent

        /** Past the engine, [replacing] before the cursor taken back first. */
        data class Commit(val text: String, val replacing: String) : Sent
    }

    /** A digit's or a mark's key pressed at [time]; [marks] and [nineOne] what 1 shows, [upper] English's Shift, [spells] whether English guesses the word. */
    class Now(
        val time: Long = 0,
        val composing: Boolean = false,
        val marks: Map<String, String> = emptyMap(),
        val nineOne: List<String> = emptyList(),
        val upper: Boolean = false,
        val spells: Boolean = false,
    )

    /** [node]'s taps are filed by [char] for the slips between neighbours, read by where down it they fell if [stacked]. */
    class Typing(val node: KeyNode, val char: Char, val stacked: Boolean)

    private val kept = KeyPolicyDoor.Kept(72) {
        number(kind.ordinal).flag(semicolon).number(multiTapMillis)
        if (groups != null) add(groups.packed()) else number(0)
    }

    /** The marks the table typed has in its codes. */
    var tableKeys: String = ""
        set(value) {
            if (field == value) return
            field = value
            kept.call(5) { text(value) }
        }

    /** The nine keys' letters, the user's. */
    fun letters(letters: NineKeyLetters) = apply { kept.call(4) { nineKeys(letters) } }

    private fun Packed.key(node: KeyNode) =
        text(node.id).text(node.actions["send"].orEmpty()).text(node.label.orEmpty()).text(node.letters?.group.orEmpty())

    private fun Packed.pressed(across: Float, down: Float, now: Now) = apply {
        val touched = !across.isNaN() && !down.isNaN()
        flag(touched)
        if (touched) number(across).number(down)
        number(now.time).flag(now.composing).flag(now.upper).flag(now.spells)
        number(now.marks.size)
        now.marks.forEach { (key, mark) -> text(key).text(mark) }
        texts(now.nineOne)
    }

    /** Null: none of these, the keyboard's own to act on. */
    private fun Packed.Reader.sent(): Sent? = when (number()) {
        0 -> null
        1 -> Sent.Key(number())
        else -> Sent.Commit(text()!!, text()!!)
    }

    /** [node] tapped so far [across] and [down] it, NaN where no touch did. */
    fun press(node: KeyNode, across: Float = Float.NaN, down: Float = Float.NaN, now: Now = Now()): Sent? =
        kept.call(0) { key(node).pressed(across, down, now) }?.sent()

    /** A key whose layout's action is [send], drawn as [label]. */
    fun press(send: String, label: String = "", across: Float = Float.NaN, down: Float = Float.NaN, now: Now = Now()): Sent? =
        kept.call(0) { text("").text(send).text(label).text("").pressed(across, down, now) }?.sent()

    /** A long press's or a swipe's one character. */
    fun picked(c: Char, spells: Boolean = false): Sent? = kept.call(1) { text(c.toString()).flag(spells) }?.sent()

    /** The letter [digit] would type now were it pressed again. */
    fun peek(digit: Char, time: Long): String? = kept.call(2) { text(digit.toString()).number(time) }?.text()

    /** Those of [nodes] a tap types with. */
    fun typing(nodes: List<KeyNode>): List<Typing> {
        typed?.takeIf { it.first === nodes }?.let { return it.second }
        return kept.call(3) {
            number(nodes.size)
            nodes.forEach { key(it) }
        }?.run {
            nodes.mapNotNull { node -> text()!!.takeIf { it.isNotEmpty() }?.let { Typing(node, it[0], stacked = it.length > 1) } }
        }.orEmpty().also { typed = nodes to it }
    }

    // asked at each touch, of the same scene's keys for the most part
    private var typed: Pair<List<KeyNode>, List<Typing>>? = null

    /** The next press is a key of its own. */
    fun reset() {
        kept.call(6)
    }

    companion object {
        /** What the nine keys' 1 types, drawn as [label]. */
        fun ones(label: String?, nineOne: List<String>, marks: Map<String, String>): List<String> = KeyPolicyDoor.ask(551) {
            text(label.orEmpty()).texts(nineOne).number(marks.size)
            marks.forEach { (key, mark) -> text(key).text(mark) }
        }?.all { text()!! }.orEmpty()
    }
}
