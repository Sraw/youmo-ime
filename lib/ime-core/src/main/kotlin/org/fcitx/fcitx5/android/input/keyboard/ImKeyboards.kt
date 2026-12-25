/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.scene.layout.TableKeys

/**
 * An on-screen keyboard an input method is typed on. The app stores its own enums' names (PinyinKeyboard and
 * kin in AppPrefs), so this one may be renamed. [CUSTOM]: a user's own layout, stored beside it.
 */
enum class ImKeyboard { FULL, KEYS18, KEYS14, NINE_KEYS, ZHUYIN_NINE, ZHUYIN_FULL, CUSTOM }

/**
 * A user's layout as the keyboard options see it: [basedOn] is the board it is drawn as where it cannot be;
 * [drawn] false means its base is drawn instead; [stamp] changes with its file; [pads] only for a number board.
 */
data class CustomChoice(
    val id: String,
    val name: String,
    val family: String,
    val basedOn: String?,
    val groups: List<String> = emptyList(),
    val drawn: Boolean = true,
    val tableKeys: String = "",
    val stamp: String = "",
    val pads: List<String> = emptyList(),
)

/** Which keyboards each input method offers and which layout the screen shows for it; the app passes the prefs in. */
object ImKeyboards {

    enum class Layout {
        TEXT,
        PINYIN14,
        PINYIN18,
        PINYIN_NINE,
        SHUANGPIN18,
        SHUANGPIN14,
        SHUANGPIN_NINE,
        SHUANGPIN17,
        ZHUYIN_NINE,
        ZHUYIN_FULL,
        ENGLISH_NINE,

        /** 笔画's own: no choice of keyboard. */
        STROKE,
    }

    /** [ImKeyboard.FULL] where never chosen; the tables share one choice [table]; a custom id missing from [customs] does not read. */
    data class Chosen(
        val pinyin: ImKeyboard = ImKeyboard.FULL,
        val shuangpin: ImKeyboard = ImKeyboard.FULL,
        val english: ImKeyboard = ImKeyboard.FULL,
        val table: ImKeyboard = ImKeyboard.FULL,
        val layouts: Map<String, String> = emptyMap(),
        val customs: Map<String, CustomChoice> = emptyMap(),
    ) {
        fun of(im: String): ImKeyboard = when (im) {
            InputMethodCatalog.PINYIN -> pinyin
            InputMethodCatalog.SHUANGPIN -> shuangpin
            InputMethodCatalog.ENGLISH -> english
            else -> if (InputMethodCatalog.hasTableKeys(im)) table else ImKeyboard.FULL
        }

        fun layoutOf(im: String): String? = layouts[slot(im)]?.takeIf { of(im) == ImKeyboard.CUSTOM }

        fun customOf(im: String): CustomChoice? = layoutOf(im)?.let(customs::get)
    }

    fun slot(im: String): String = if (InputMethodCatalog.hasTableKeys(im)) TABLE else im

    const val TABLE = "table"

    val SLOTS = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH, TABLE)

    private val ALL = listOf(ImKeyboard.FULL, ImKeyboard.KEYS18, ImKeyboard.KEYS14, ImKeyboard.NINE_KEYS)

    /**
     * None for a table, nor for 双拼 under a [scheme] with a keyboard of its own. 双拼's 14 keys not under a [scheme] that
     * types `;` (微软: ing), which no key of theirs has.
     */
    fun choices(im: String, scheme: ShuangpinScheme): List<ImKeyboard> = when (im) {
        // pinyin typed in zhuyin too: two keyboards of its own
        InputMethodCatalog.PINYIN -> ALL + ImKeyboard.ZHUYIN_NINE + ImKeyboard.ZHUYIN_FULL
        InputMethodCatalog.SHUANGPIN -> when {
            ownKeyboard(scheme) -> emptyList()
            has14(scheme) -> ALL
            else -> ALL - ImKeyboard.KEYS14
        }
        InputMethodCatalog.ENGLISH -> listOf(ImKeyboard.FULL, ImKeyboard.NINE_KEYS)
        else -> emptyList()
    }

    fun has14(scheme: ShuangpinScheme): Boolean = !scheme.types(';')

    /** 乱序17's keys are its own 17, no grouping of the 26: nothing else is offered under it, nor a user's layout. */
    fun ownKeyboard(scheme: ShuangpinScheme): Boolean = scheme === ShuangpinScheme.LUAN17

    /** The keys of the table [im] a layout for letters lacks, for 用在… to say; empty where it has them or is no such layout; in the board crate `table_lacks`. */
    fun tableLacks(im: String, layout: CustomChoice): String =
        if (layout.drawn && layout.family == LETTERS) TableKeys.missing(im, layout.tableKeys) else ""

    /**
     * Whether [im] may be typed on a user's [layout]: `letters` by every input method that chooses (a table if it
     * has that table's code keys); `nine` by pinyin, 双拼, English; `grouped` by pinyin, and 双拼 if its groups are the 14 or 18 keys';
     * the two 注音 ones by pinyin; 乱序17's by 双拼 under 乱序17, which takes no other.
     */
    fun usable(im: String, layout: CustomChoice, scheme: ShuangpinScheme): Boolean {
        if (!layout.drawn) return false
        if (im == InputMethodCatalog.SHUANGPIN && ownKeyboard(scheme)) return layout.family == LUAN17
        val table = InputMethodCatalog.hasTableKeys(im)
        return when (layout.family) {
            LETTERS -> im in TYPED || (table && tableLacks(im, layout).isEmpty())
            NINE -> im in TYPED
            ZHUYIN, ZHUYIN_NINE -> im == InputMethodCatalog.PINYIN
            LUAN17 -> false
            GROUPED -> when (im) {
                InputMethodCatalog.PINYIN -> true
                InputMethodCatalog.SHUANGPIN -> when (groupedAs(layout)) {
                    ImKeyboard.KEYS14 -> has14(scheme)
                    ImKeyboard.KEYS18 -> true
                    else -> false
                }
                else -> false
            }
            else -> false
        }
    }

    /** The built-in keyboard the engine reads a grouped layout as, null for groups of its own. */
    fun groupedAs(layout: CustomChoice): ImKeyboard? {
        if (layout.family != GROUPED) return null
        return when (SceneGroups.letters(layout.groups)) {
            NineKeyLetters.G14 -> ImKeyboard.KEYS14
            NineKeyLetters.G18 -> ImKeyboard.KEYS18
            else -> null
        }
    }

    /** What is drawn in a layout's place where it cannot be, or once deleted; full for none. */
    fun baseOf(layout: CustomChoice?): ImKeyboard = when (layout?.basedOn) {
        "k18" -> ImKeyboard.KEYS18
        "k14" -> ImKeyboard.KEYS14
        "nine" -> ImKeyboard.NINE_KEYS
        "zhuyin" -> ImKeyboard.ZHUYIN_FULL
        "zhuyin-nine" -> ImKeyboard.ZHUYIN_NINE
        else -> ImKeyboard.FULL
    }

    /**
     * The keyboard [im] is typed on: an unoffered choice falls to the nearest (the 14 keys under 微软 to the 18);
     * a user's layout if [usable], else its base where [im] has it, else full (the preference left as it is).
     */
    fun effective(im: String, chosen: ImKeyboard, scheme: ShuangpinScheme, custom: CustomChoice? = null): ImKeyboard {
        if (chosen == ImKeyboard.CUSTOM) {
            return if (custom != null && usable(im, custom, scheme)) ImKeyboard.CUSTOM else effective(im, baseOf(custom), scheme)
        }
        val offered = choices(im, scheme)
        return when {
            chosen in offered -> chosen
            chosen == ImKeyboard.KEYS14 && ImKeyboard.KEYS18 in offered -> ImKeyboard.KEYS18
            else -> ImKeyboard.FULL
        }
    }

    /** The tables choose alike; the first stands for them, as a layout with its keys missing types none of them. */
    fun imOf(slot: String): String = if (slot == TABLE) InputMethodCatalog.TABLES.keys.first() else slot

    /** [on]: it; else, where it was its keyboard, as [afterDelete]; null to leave as it is. */
    fun ticked(chosen: Chosen, slot: String, layout: CustomChoice, on: Boolean, scheme: ShuangpinScheme): ImKeyboard? = when {
        on -> ImKeyboard.CUSTOM
        chosen.layoutOf(imOf(slot)) == layout.id -> effective(imOf(slot), baseOf(layout), scheme)
        else -> null
    }

    /** What [im]'s keys were typed on, for retyping: [groups] only for a grouped layout of its own groups (others type the built-in codes). */
    data class TypedWith(val layout: Layout, val scheme: ShuangpinScheme?, val groups: List<String>? = null)

    /** [layout] is the built-in one it is typed as; [custom] the user's drawn in its place. */
    data class Shown(val layout: Layout, val custom: CustomChoice? = null)

    /** A user's layout drawn where [im] chose one and may type on it; English's nine keys fall to full in a password. */
    fun shown(im: String, chosen: Chosen, scheme: ShuangpinScheme, password: Boolean = false): Shown {
        val custom = chosen.customOf(im)
        if (effective(im, chosen.of(im), scheme, custom) != ImKeyboard.CUSTOM || custom == null) return Shown(layoutOf(im, chosen, scheme, password))
        if (im == InputMethodCatalog.SHUANGPIN && ownKeyboard(scheme)) return Shown(Layout.SHUANGPIN17, custom)
        val keyboard = when (custom.family) {
            LETTERS -> ImKeyboard.FULL
            NINE -> ImKeyboard.NINE_KEYS
            ZHUYIN -> ImKeyboard.ZHUYIN_FULL
            ZHUYIN_NINE -> ImKeyboard.ZHUYIN_NINE
            else -> groupedAs(custom) ?: ImKeyboard.KEYS14
        }
        val layout = layoutOf(im, keyboard, password)
        // English's nine keys in a password: the full keyboard, the app's
        return Shown(layout, custom.takeIf { layout != Layout.TEXT || custom.family == LETTERS })
    }

    /** In a [password] field English's the full keyboard whatever it chose. */
    fun layoutOf(im: String, chosen: Chosen, scheme: ShuangpinScheme, password: Boolean = false): Layout {
        if (im == InputMethodCatalog.SHUANGPIN && ownKeyboard(scheme)) return Layout.SHUANGPIN17
        val custom = chosen.customOf(im)
        if (chosen.of(im) == ImKeyboard.CUSTOM && custom != null && effective(im, ImKeyboard.CUSTOM, scheme, custom) == ImKeyboard.CUSTOM) {
            return shown(im, chosen, scheme, password).layout
        }
        return layoutOf(im, effective(im, chosen.of(im), scheme, custom), password)
    }

    private fun layoutOf(im: String, keyboard: ImKeyboard, password: Boolean): Layout {
        return when (im) {
            InputMethodCatalog.PINYIN -> when (keyboard) {
                ImKeyboard.FULL -> Layout.TEXT
                ImKeyboard.KEYS18 -> Layout.PINYIN18
                ImKeyboard.KEYS14 -> Layout.PINYIN14
                ImKeyboard.NINE_KEYS -> Layout.PINYIN_NINE
                ImKeyboard.ZHUYIN_NINE -> Layout.ZHUYIN_NINE
                ImKeyboard.ZHUYIN_FULL -> Layout.ZHUYIN_FULL
                ImKeyboard.CUSTOM -> Layout.TEXT
            }
            InputMethodCatalog.SHUANGPIN -> when (keyboard) {
                ImKeyboard.FULL -> Layout.TEXT
                ImKeyboard.KEYS18 -> Layout.SHUANGPIN18
                ImKeyboard.KEYS14 -> Layout.SHUANGPIN14
                ImKeyboard.NINE_KEYS -> Layout.SHUANGPIN_NINE
                // not offered: effective has made them FULL; a layout of the user's: shown's own
                ImKeyboard.ZHUYIN_NINE, ImKeyboard.ZHUYIN_FULL, ImKeyboard.CUSTOM -> Layout.TEXT
            }
            InputMethodCatalog.ENGLISH -> if (keyboard == ImKeyboard.NINE_KEYS && !password) Layout.ENGLISH_NINE else Layout.TEXT
            InputMethodCatalog.STROKE -> Layout.STROKE
            else -> Layout.TEXT
        }
    }

    private const val LETTERS = "letters"
    private const val NINE = "nine"
    private const val GROUPED = "grouped"
    private const val ZHUYIN = "zhuyin"
    private const val ZHUYIN_NINE = "zhuyin-nine"
    private const val LUAN17 = "luan17"

    // a table aside: usable
    private val TYPED = setOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH)
}
