/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.rs.KeyPolicyDoor
import org.fcitx.fcitx5.android.engine.rs.Packed
import org.fcitx.fcitx5.android.engine.rs.chosen
import org.fcitx.fcitx5.android.engine.rs.custom
import org.fcitx.fcitx5.android.engine.rs.customs
import org.fcitx.fcitx5.android.engine.rs.keyboard
import org.fcitx.fcitx5.android.engine.rs.scheme

/**
 * Which of the user's layouts each slot's ([ImKeyboards.SLOTS]) keyboard choice lists (⋯ → 切键盘, an input method's 键盘), as
 * [text] is stored; the board crate's `offered_layouts` decides. Where the library did not load none is listed and the text stays as it is.
 */
@ConsistentCopyVisibility
data class OfferedLayouts private constructor(private val text: String) {

    private inline fun ask(op: Int, values: Packed.() -> Unit) = KeyPolicyDoor.ask(op) {
        text(text)
        values()
    }

    fun of(slot: String): List<String> = ask(OF) { text(slot) }?.all { text()!! }.orEmpty()

    fun with(slot: String, id: String): OfferedLayouts = changed { number(0).text(slot).text(id) }

    fun without(slot: String, id: String): OfferedLayouts = changed { number(1).text(slot).text(id) }

    /** Deleted, or a file new under an id left behind (a restore that could not bring its file): on nowhere. */
    fun withoutAnywhere(id: String): OfferedLayouts = changed { number(2).text(id) }

    private inline fun changed(values: Packed.() -> Unit) = ask(CHANGE, values)?.let { OfferedLayouts(it.text()!!) } ?: this

    /** Those of [all] (in its order) [im]'s keyboard choice lists: on for it, or its current one. Not held to [ImKeyboards.Rules.usable]. */
    fun listed(im: String, chosen: ImKeyboards.Chosen, all: List<CustomChoice>): List<CustomChoice> = ask(LISTED) {
        text(im)
        chosen(chosen)
        customs(all)
    }?.all { all[number()] }.orEmpty()

    /** 用在：… under [id]'s card, and 用在…'s ticks: the slots listing it now ([layout] null: one that does not read). */
    fun usedBy(chosen: ImKeyboards.Chosen, id: String, layout: CustomChoice?, scheme: ShuangpinScheme): List<String> = ask(USED_BY) {
        chosen(chosen)
        text(id).scheme(scheme).custom(layout)
    }?.all { text()!! }.orEmpty()

    /** What to store, and each slot's keyboard to set ([ImKeyboard.CUSTOM]: the layout asked of). */
    data class Ticked(val offered: OfferedLayouts, val keyboards: Map<String, ImKeyboard>)

    /**
     * 用在… confirmed for [layout] over [asked] with [ticked] on: one ticked anew is on and used; one left ticked stays as it
     * is; one unticked is off, back on its base where it was in use. [ask] (an import's question): only adds.
     */
    fun afterTicks(chosen: ImKeyboards.Chosen, layout: CustomChoice, scheme: ShuangpinScheme, asked: List<String>, ticked: Collection<String>, ask: Boolean): Ticked = ask(TICKED) {
        chosen(chosen)
        scheme(scheme).custom(layout)
        texts(asked).texts(ticked).flag(ask)
    }?.run { Ticked(OfferedLayouts(text()!!), all { text()!! to keyboard()!! }.toMap()) } ?: Ticked(this, emptyMap())

    fun serialize(): String = text

    companion object {
        const val HEADER = "@1"

        val NONE = OfferedLayouts(HEADER)

        /** Null where nothing is stored ("" too) or under another head (a later version's backup). */
        fun parse(text: String?): OfferedLayouts? = KeyPolicyDoor.ask(PARSE) { text(text.orEmpty()) }?.text()?.let(::OfferedLayouts)

        /** [parse], else each slot's current one of [chosen] alone (an upgrade, an older backup restored). */
        fun read(text: String?, chosen: ImKeyboards.Chosen): OfferedLayouts =
            OfferedLayouts(KeyPolicyDoor.ask(READ) { text(text.orEmpty()).chosen(chosen) }?.text() ?: text.orEmpty())

        // layouts_door.rs's
        private const val PARSE = 541
        private const val READ = 542
        private const val OF = 543
        private const val CHANGE = 544
        private const val LISTED = 545
        private const val USED_BY = 546
        private const val TICKED = 547
    }
}
