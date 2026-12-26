/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

import org.fcitx.fcitx5.android.engine.phrase.TextVariables
import org.fcitx.fcitx5.android.engine.table.TableKeyboard
import org.fcitx.fcitx5.android.input.keyboard.AddressKeys
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.input.keyboard.KeySwipe
import org.fcitx.fcitx5.android.input.shortcut.KeyCommand
import org.fcitx.fcitx5.android.input.shortcut.KeyShortcut
import org.fcitx.fcitx5.android.input.shortcut.KeyMarkText
import org.fcitx.fcitx5.android.input.shortcut.SwipeOrientation
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlot
import org.fcitx.fcitx5.android.input.shortcut.SwipeSlots
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.scene.keys.SlotDefaults
import java.util.Calendar

/** What the 26 keys show, as qwerty.xml's `when=` asks; the keyboard decides each as it always has. */
data class TextBoardState(
    /** `ing` on `;` (semicolonKey). */
    val semicolonScheme: Boolean = false,
    /** 确定 in Return's place while a code is typed. */
    val table: Boolean = false,
    /** Which it is, as `table=` names it: the nine keys' 1 is 自然码's own. */
    val tableName: String = "table",
    /** TableKeyboard.lookUpKey: its 拼 key in Shift's place. */
    val tableLookUp: Boolean = false,
    /** The board's `table_extra`: `semicolon` or `star`. */
    val tableExtra: String? = null,
    val lookingUp: Boolean = false,
    /** Return commits it (ReturnKeyAppearance.composing). */
    val composing: Boolean = false,
    val address: AddressKeys = AddressKeys.NONE,
    val langKey: Boolean = true,
    val holdVoice: Boolean = false,
    /** TableKeyboard.labelled: `{root:x}` on them. */
    val roots: Boolean = false,
    /** ShiftSeparator.on: 分词 in Shift's place. */
    val separating: Boolean = false,
) {
    fun input(): Input = Input(
        ime = when {
            semicolonScheme -> "shuangpin"
            table -> "table"
            else -> "pinyin"
        },
        schemeTypes = if (semicolonScheme) setOf("semicolon") else emptySet(),
        table = if (table) tableName else null,
        roots = roots,
        tableLookUp = table && tableLookUp,
        tableExtra = tableExtra,
        field = when (address) {
            AddressKeys.URL -> "url"
            AddressKeys.EMAIL -> "email"
            AddressKeys.NONE -> "text"
        },
        voice = holdVoice,
        holdVoice = holdVoice,
        langKey = langKey,
        // asked only of a table and pinyin/双拼: elsewhere (English's word) each key typed would make a new scene the same as before
        composing = composing && table || separating,
        lookingUp = lookingUp,
    )
}

/** `{root:x}`: what a table shows over a letter ([TableKeyboard.label]); corners are the resolver's. */
object SceneLetters {
    private val LETTERS = 'a'..'z'

    /** "" for a letter with none, for which the engine's `{root:x}` falls back on `{case:x}`. */
    fun roots(table: TableKeyboard?): Map<String, String> =
        if (table?.labelled != true) emptyMap() else LETTERS.associate { c -> "root:$c" to table.label(c).orEmpty() }
}

/** Each key's two swipe slots, 上滑 and 下滑, where each draws. */
object SceneMarks {

    /** A table's roots take [charShortcuts]' room; a long press's first by the key's name (none: nothing drawn). */
    @Suppress("LongParameterList")
    fun settings(
        slots: SwipeSlots,
        ways: KeySwipe.Ways,
        upAt: KeyMarks.At,
        downAt: KeyMarks.At,
        charShortcuts: Boolean,
        names: Collection<String>,
        firsts: Map<String, String?> = emptyMap(),
        now: () -> Calendar = Calendar::getInstance,
        commandTexts: Map<KeyCommand, String> = emptyMap(),
        fill: TextVariables.Fill,
    ): MarkSettings {
        val marks = HashMap<String, MarkContent>()
        val user = HashSet<String>()
        // one time for every mark of the board, read at the first with variables, so two keys' `$minute` never differ
        val at by lazy(now)
        // the names as a layout reads them, one a key (`full/q`, `fn/space`): a slot stored by the same
        for (name in names) {
            for (up in listOf(true, false)) {
                if (slots.isSet(name, up)) user += "$name:${if (up) "up" else "down"}"
                marks["$name:${if (up) "up" else "down"}"] = when (val slot = slots.resolve(name, up)) {
                    SwipeSlot.First -> firsts[name]?.let(::symbol) ?: MarkContent.Empty
                    else -> of(slot, commandTexts, fill) { at } ?: MarkContent.Empty
                }
            }
        }
        return MarkSettings(
            upAt = upAt,
            downAt = downAt,
            charShortcuts = charShortcuts,
            upOn = ways.up,
            downOn = ways.down,
            firstUp = slots.orientation == SwipeOrientation.FirstUp,
            shortcuts = marks,
            user = user,
        )
    }

    /** Its variants' too, and the included [fragments]'. */
    fun names(layout: Layout, fragments: Collection<Fragment> = emptyList()): Set<String> =
        (layout.parts.filterIsInstance<Row>() + fragments.flatMap { it.rows })
            .flatMap { it.cells }.filterIsInstance<Key>()
            .flatMap { k -> listOf(k.attrs.shortcut) + k.variants.map { it.attrs.shortcut } }
            .filterNotNull().toSet()

    /** As a swipe's text is (KeyMarkText): two characters as seen and 「…」; typed and said whole. */
    fun symbol(first: String): MarkContent = MarkContent.Symbol(KeyMarkText.of(first))

    /** [now] asked of a text of variables alone: marks are made at each state, some 30-70 slots. */
    fun content(s: KeyShortcut, fill: TextVariables.Fill, now: () -> Calendar): MarkContent? = when (s) {
        is KeyShortcut.Command -> MarkContent.Icon(icon(s.command))
        // whole, as a name is: squeezed, then two characters and 「…」, then one, where the key has no room; whitespace alone
        // its signs
        is KeyShortcut.Text -> (if (s.variables) s.typed(now(), fill) else s.text).takeIf { it.isNotEmpty() }?.let {
            if (KeyMarkText.line(it).isEmpty()) MarkContent.Text(KeyMarkText.of(it), KeyMarkText.shorter(it)) else named(it, MarkContent.Text.SIGN)
        }
        is KeyShortcut.Press -> symbol("${s.c}")
        KeyShortcut.None -> null
    }

    /**
     * A slot's 显示为 ([SwipeSlot.label]) or a command [SwipeSlot.Command.asText]'s name in [commandTexts] (the app's
     * language), each drawn whole as a name is; a label cut as a text slot's where that has no room, then the text's sign or
     * the command's icon, also where the language names no such command.
     */
    fun of(slot: SwipeSlot, commandTexts: Map<KeyCommand, String>, fill: TextVariables.Fill, now: () -> Calendar): MarkContent? {
        if (slot is SwipeSlot.Text) {
            slot.label?.let {
                val fillsIn = slot.variables && TextVariables.fillsIn(it)
                return named(if (fillsIn) KeyShortcut.Text(it, true).typed(now(), fill) else it, MarkContent.Text.SIGN)
            }
        }
        if (slot !is SwipeSlot.Command || !slot.asText) return content(slot.shortcut, fill, now)
        val icon = MarkContent.Icon(icon(slot.command))
        // a command this language doesn't name (English's strokes) can't be ticked here, so its icon, the label kept for another
        val name = commandTexts[slot.command]?.takeIf { it.isNotEmpty() } ?: return icon
        return slot.label?.let { named(it, icon) } ?: MarkContent.Text(name, sign = icon)
    }

    // a text's own (its sign the text's) steps down to one character and 「…」 before the sign, as 0.7.2's cut text did; a
    // command's name goes to its icon after two
    private fun named(label: String, sign: MarkContent.Icon): MarkContent.Text {
        val line = KeyMarkText.line(label)
        val two = KeyMarkText.of(line).takeIf { it != line }
        val one = KeyMarkText.shorter(line)
        val shortest = if (two != null && sign == MarkContent.Text.SIGN) one else null
        return MarkContent.Text(line, two ?: one, sign, named = true, shortest = shortest)
    }

    /** SlotDefaults.icon's names; the app draws each name's drawable. */
    fun icon(command: KeyCommand): String = SlotDefaults.icon(command.key)
}
