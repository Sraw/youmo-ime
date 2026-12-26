/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.scene.SceneGroups
import org.fcitx.fcitx5.android.scene.layout.OnSplit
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
    val onSplit: OnSplit = OnSplit.Side,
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

        /** A 码表's, on keys of several letters; on the full keyboard it is [TEXT]. */
        TABLE18,
        TABLE14,
        TABLE_NINE,
    }

    /** [ImKeyboard.FULL] where never chosen; [table] is the tables' one choice, all they had before each had its own in [tables]: one not in it is still typed on that. A custom id missing from [customs] does not read. */
    data class Chosen(
        val pinyin: ImKeyboard = ImKeyboard.FULL,
        val shuangpin: ImKeyboard = ImKeyboard.FULL,
        val english: ImKeyboard = ImKeyboard.FULL,
        val table: ImKeyboard = ImKeyboard.FULL,
        val tables: Map<String, ImKeyboard> = emptyMap(),
        val layouts: Map<String, String> = emptyMap(),
        val customs: Map<String, CustomChoice> = emptyMap(),
    ) {
        fun of(im: String): ImKeyboard = when (im) {
            InputMethodCatalog.PINYIN -> pinyin
            InputMethodCatalog.SHUANGPIN -> shuangpin
            InputMethodCatalog.ENGLISH -> english
            TABLE -> table
            else -> if (InputMethodCatalog.hasTableKeys(im)) tables[im] ?: table else ImKeyboard.FULL
        }

        fun layoutOf(im: String): String? = layouts[if (InputMethodCatalog.hasTableKeys(im) && im !in tables) TABLE else im]?.takeIf { of(im) == ImKeyboard.CUSTOM }

        fun customOf(im: String): CustomChoice? = layoutOf(im)?.let(customs::get)
    }

    /** What the tables chose alike before each had its own keyboard, as it is stored. */
    const val TABLE = "table"

    /** The input methods with a choice of keyboard. */
    val SLOTS = listOf(InputMethodCatalog.PINYIN, InputMethodCatalog.SHUANGPIN, InputMethodCatalog.ENGLISH) + InputMethodCatalog.TABLES.keys

    /**
     * Which keyboards an input method offers, who may be typed on a layout, and what is drawn: the board crate's `im_keyboards`
     * decides, on the three platforms alike. Engine-binding's RustImKeyboards asks it, which this module cannot reach.
     */
    interface Rules {
        fun choices(im: String, scheme: ShuangpinScheme): List<ImKeyboard>

        fun usable(im: String, layout: CustomChoice, scheme: ShuangpinScheme): Boolean

        fun effective(im: String, chosen: ImKeyboard, scheme: ShuangpinScheme, custom: CustomChoice? = null): ImKeyboard

        fun layoutOf(im: String, chosen: Chosen, scheme: ShuangpinScheme, password: Boolean = false): Layout
    }

    fun has14(scheme: ShuangpinScheme): Boolean = !scheme.types(';')

    /** The keys of the table [im] a layout lacks, for 用在… to say; empty where it has them or is no layout for letters; in the board crate `table_lacks`. */
    fun tableLacks(im: String, layout: CustomChoice): String =
        if (layout.drawn && layout.family in TableKeys.FAMILIES) TableKeys.missing(im, layout.tableKeys) else ""

    /** What is drawn in a layout's place where it cannot be, or once deleted; full for none. */
    fun baseOf(layout: CustomChoice?): ImKeyboard = when (layout?.basedOn) {
        "k18" -> ImKeyboard.KEYS18
        "k14" -> ImKeyboard.KEYS14
        "nine" -> ImKeyboard.NINE_KEYS
        "zhuyin" -> ImKeyboard.ZHUYIN_FULL
        "zhuyin-nine" -> ImKeyboard.ZHUYIN_NINE
        else -> ImKeyboard.FULL
    }

    /** What [im]'s keys were typed on, for retyping: [groups] only for a grouped layout of its own groups (others type the built-in codes). */
    data class TypedWith(val layout: Layout, val scheme: ShuangpinScheme?, val groups: List<String>? = null)

    /** [layout] is the built-in one it is typed as; [custom] the user's drawn in its place. */
    data class Shown(val layout: Layout, val custom: CustomChoice? = null)
}
