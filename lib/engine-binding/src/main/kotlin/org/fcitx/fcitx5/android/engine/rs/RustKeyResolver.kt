/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.learn.LearnClock
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.keys.KeyEdit
import org.fcitx.fcitx5.android.input.keys.KeyLists
import org.fcitx.fcitx5.android.input.keys.KeyPopup
import org.fcitx.fcitx5.android.input.keys.KeyState
import org.fcitx.fcitx5.android.input.keys.ResolvedKey
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.keys.Commit
import org.fcitx.fcitx5.android.scene.keys.DefaultList
import org.fcitx.fcitx5.android.scene.keys.Item
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.fcitx.fcitx5.android.scene.keys.KeyboardVariant
import org.fcitx.fcitx5.android.scene.keys.NodeFacts
import java.util.Calendar

internal fun Packed.pairs(pairs: Map<String, String>) = apply {
    number(pairs.size)
    pairs.forEach { (a, b) -> text(a).text(b) }
}

private fun Packed.facts(f: NodeFacts) {
    text(f.text).text(f.label).flag(f.typing).text(f.popup?.from)
    f.popup?.let { p ->
        text(p.preset).number(p.items.size)
        p.items.forEach { (a, b) -> text(a).text(b) }
        pairs(p.options)
    }
    text(f.letters).text(f.layoutFirst).number(f.place).flag(f.function).flag(f.markOff)
}

private fun Packed.Reader.item(): Item {
    val text = text()!!
    return Item(
        text,
        when (number()) {
            0 -> Commit.AsKey
            1 -> Commit.AsIs
            2 -> Commit.Keypad(text()!!.single())
            else -> Commit.Action(text()!!)
        },
    )
}

private fun Packed.Reader.items() = List(number()) { item() }

private fun Packed.Reader.maybeItem() = if (flag()) item() else null

private fun Packed.Reader.mark(): MarkContent = when (number()) {
    0 -> MarkContent.Empty
    1 -> MarkContent.Symbol(text()!!)
    2 -> MarkContent.Icon(text()!!)
    else -> {
        val (text, shorter, shortest) = Triple(text()!!, text(), text())
        MarkContent.Text(text, shorter, MarkContent.Icon(text()!!), flag(), shortest)
    }
}

/**
 * Every key from its defaults and the user's lists and slots, decided by the board crate's `KeyResolver` ([KeyPolicyDoor]).
 * Main thread only. Where the library did not load no key has a long press nor a mark.
 */
class RustKeyResolver(
    variant: KeyboardVariant,
    private val lists: KeyLists,
    private val slots: SwipeSlots,
    private val nodes: List<Pair<String, NodeFacts>>,
    private val clock: LearnClock,
) {
    private val kept = KeyPolicyDoor.Kept(RESOLVER) {
        number(variant.form.ordinal).pairs(variant.nineLetters.mapKeys { "${it.key}" }).flag(variant.semicolon).flag(variant.splitSemicolon)
        text(lists.serialize()).text(slots.serialize()).number(nodes.size)
        nodes.forEach { (name, f) -> text(name).facts(f) }
    }

    private fun call(op: Int, values: Packed.() -> Unit = {}) = kept.call(op) {
        number(clockNumber(clock.calendar()))
        values()
    }

    private val rate: Int = call(RATE)?.number() ?: 0

    /** [KeyState.moment] of [clock]: none where no list fills in variables. */
    fun moment(clock: Calendar): Long = when (rate) {
        0 -> 0
        1 -> clockNumber(clock) / 100
        else -> clockNumber(clock)
    }

    // the state the crate has, and what it answered for it
    private var state: KeyState? = null
    private val resolved = HashMap<KeyId, ResolvedKey>()
    private var marks: MarkSettings? = null
    private var readings: Map<String, String>? = null
    private var drawn: List<String>? = null

    private fun tell(now: KeyState) {
        if (now == state) return
        state = now
        resolved.clear()
        marks = null
        readings = null
        drawn = null
        call(STATE) {
            flag(now.caps).flag(now.roots != null)
            now.roots?.let { roots -> pairs(rootKeys.mapNotNull { c -> roots(c)?.let { "$c" to it } }.toMap()) }
            pairs(now.punctuation).flag(now.letterCorners).flag(now.ways.up).flag(now.ways.down).flag(now.ways.left).flag(now.ways.right)
            number(now.spots.symbol.ordinal).number(now.spots.shortcut.ordinal).number(now.leftAt.ordinal).number(now.rightAt.ordinal)
            number(now.moment)
            pairs(now.commandTexts.mapKeys { it.key.key })
            text(now.besideOne.lists).flag(now.besideOne.english).text(now.besideOne.field)
        }
    }

    // the full keyboard's keys of one character, which a table may have roots on
    private val rootKeys: Set<Char> by lazy(LazyThreadSafetyMode.NONE) {
        nodes.mapNotNullTo(('a'..'z').toMutableSet()) { (name, _) -> KeyId.of(name).takeIf { it.form == "full" }?.key?.singleOrNull() }
    }

    fun defaultOf(id: KeyId, caps: Boolean = false): DefaultList? = call(DEFAULT_OF) { text(id.name).flag(caps) }?.run {
        if (flag()) DefaultList(items(), items(), maybeItem(), number()) else null
    }

    fun edit(id: KeyId): KeyEdit = call(EDIT) { text(id.name) }?.run {
        val first = text()
        KeyEdit(all { text()!! }, first, lists[id])
    } ?: KeyEdit(emptyList(), null, lists[id])

    fun output(item: Item, template: String?): String = template?.let { t -> call(OUTPUT) { text(t) }?.text() } ?: item.text

    fun resolve(id: KeyId, state: KeyState): ResolvedKey {
        tell(state)
        return resolved.getOrPut(id) { call(RESOLVE) { text(id.name) }?.resolved(id) ?: none(id) }
    }

    private fun swipe(id: KeyId, char: Boolean, first: Item?) =
        KeySwipe.Key(char, slots.resolve(id.name, up = true), slots.resolve(id.name, up = false), hasFirst = first != null)

    private fun none(id: KeyId) = ResolvedKey(id, null, null, null, swipe(id, char = false, first = null), MarkContent.Empty, MarkContent.Empty)

    private fun Packed.Reader.resolved(id: KeyId): ResolvedKey {
        val popup = when (number()) {
            0 -> null
            1 -> KeyPopup.Roots(text()!!)
            else -> items().let { items ->
                KeyPopup.Items(items, items.map { text()!! }, number(), number(), number(), List(number()) { text() }, flag())
            }
        }
        val first = maybeItem()
        val shown = text()
        val (up, down) = mark() to mark()
        val (corner, template) = text() to text()
        return ResolvedKey(id, popup, first, shown, swipe(id, flag(), first), up, down, corner, template)
    }

    fun readings(state: KeyState): Map<String, String> {
        tell(state)
        return readings ?: call(READINGS)?.all { text()!! to text()!! }.orEmpty().toMap().also { readings = it }
    }

    /** The variables texts the keys' marks are filled in from. */
    fun drawnTemplates(state: KeyState): List<String> {
        if (rate == 0) return emptyList()
        tell(state)
        return drawn ?: call(DRAWN_TEMPLATES)?.all { text()!! }.orEmpty().also { drawn = it }
    }

    /** The characters the keys are set to press, by a swipe on or a long press. */
    fun pressed(state: KeyState): String {
        tell(state)
        return call(PRESSED)?.text().orEmpty()
    }

    fun marks(state: KeyState): MarkSettings {
        tell(state)
        return marks ?: call(MARKS).let { r ->
            MarkSettings(
                upAt = state.spots.symbol,
                downAt = state.spots.shortcut,
                charShortcuts = state.roots == null,
                upOn = state.ways.up,
                downOn = state.ways.down,
                leftAt = state.leftAt,
                rightAt = state.rightAt,
                leftOn = state.ways.left,
                rightOn = state.ways.right,
                firstUp = r?.flag() != false,
                user = r?.run { List(number()) { text()!! } }.orEmpty().toSet(),
                nineOne = r?.run { List(number()) { text()!! } }.orEmpty(),
                shortcuts = r?.all { text()!! to mark() }.orEmpty().toMap(),
            )
        }.also { marks = it }
    }

    private companion object {
        // policy_door.rs's and keys_door.rs's
        const val RESOLVER = 7
        const val STATE = 0
        const val RESOLVE = 1
        const val MARKS = 2
        const val READINGS = 3
        const val EDIT = 4
        const val DEFAULT_OF = 5
        const val OUTPUT = 6
        const val RATE = 7
        const val PRESSED = 8
        const val DRAWN_TEMPLATES = 9
    }
}
