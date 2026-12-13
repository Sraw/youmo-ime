/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.editing.AutoPairs
import org.fcitx.fcitx5.android.input.editing.EditorTraits
import org.fcitx.fcitx5.android.input.keyboard.AddressKeys
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.Chosen
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.Layout
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.Shown
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards.TypedWith
import org.fcitx.fcitx5.android.input.keyboard.PendingInputPolicy
import org.fcitx.fcitx5.android.input.keyboard.PendingInputPolicy.Resolution
import org.fcitx.fcitx5.android.input.keyboard.ShiftSeparator

private val SCHEMES = listOf(
    "ZIRANMA" to ShuangpinScheme.ZIRANMA,
    "MICROSOFT" to ShuangpinScheme.MICROSOFT,
    "XIAOHE" to ShuangpinScheme.XIAOHE,
    "SHOUDAO" to ShuangpinScheme.SHOUDAO,
    "LUAN17" to ShuangpinScheme.LUAN17,
)

private fun Packed.scheme(scheme: ShuangpinScheme) = text(SCHEMES.first { it.second === scheme }.first)

// its name decides nothing
internal fun Packed.custom(custom: CustomChoice?) {
    text(custom?.id)
    if (custom == null) return
    text(custom.family).text(custom.basedOn).texts(custom.groups).flag(custom.drawn).flag(custom.tableExtras).text(custom.stamp).texts(custom.pads)
}

private fun Packed.customs(customs: Collection<CustomChoice>) {
    number(customs.size)
    customs.forEach(::custom)
}

private fun Packed.chosen(chosen: Chosen) {
    for (k in listOf(chosen.pinyin, chosen.shuangpin, chosen.english, chosen.table)) number(k.ordinal)
    number(chosen.layouts.size)
    chosen.layouts.forEach { (slot, id) -> text(slot).text(id) }
    texts(chosen.customs.keys)
    customs(chosen.customs.values)
}

private fun Packed.Reader.keyboard() = text()?.let { ImKeyboard.entries[it.toInt()] }

/**
 * Which keyboards each input method offers and which is shown for it, decided by the board crate's `im_keyboards`, as
 * ime-core's [ImKeyboards]; on any thread. Where the library did not load everything is the full keyboard.
 */
object RustImKeyboards {
    fun choices(im: String, scheme: ShuangpinScheme): List<ImKeyboard> =
        KeyPolicyDoor.ask(CHOICES) { text(im).scheme(scheme) }?.all { keyboard()!! }.orEmpty()

    fun ownKeyboard(scheme: ShuangpinScheme): Boolean = KeyPolicyDoor.ask(OWN_KEYBOARD) { scheme(scheme) }?.flag() == true

    fun usable(im: String, layout: CustomChoice, scheme: ShuangpinScheme): Boolean = customs(im, scheme, listOf(layout)).isNotEmpty()

    fun customs(im: String, scheme: ShuangpinScheme, all: List<CustomChoice>): List<CustomChoice> = KeyPolicyDoor.ask(CUSTOMS) {
        text(im).scheme(scheme).customs(all)
    }?.all { all[number()] }.orEmpty()

    fun offers(im: String, scheme: ShuangpinScheme, all: List<CustomChoice>): Boolean =
        KeyPolicyDoor.ask(OFFERS) { text(im).scheme(scheme).customs(all) }?.flag() == true

    fun effective(im: String, chosen: ImKeyboard, scheme: ShuangpinScheme, custom: CustomChoice? = null): ImKeyboard =
        KeyPolicyDoor.ask(EFFECTIVE) { text(im).number(chosen.ordinal).scheme(scheme).custom(custom) }?.keyboard() ?: ImKeyboard.FULL

    /** [ImKeyboards.fallback]. */
    fun fallback(im: String, chosen: ImKeyboard, scheme: ShuangpinScheme, custom: CustomChoice? = null): ImKeyboard? =
        KeyPolicyDoor.ask(FALLBACK) { text(im).number(chosen.ordinal).scheme(scheme).custom(custom) }?.keyboard()

    /** [ImKeyboards.afterDelete]. */
    fun afterDelete(chosen: Chosen, id: String, layout: CustomChoice?, scheme: ShuangpinScheme): Map<String, ImKeyboard> =
        after(AFTER_DELETE, chosen, id, layout, scheme)

    /** [ImKeyboards.afterReplace]. */
    fun afterReplace(chosen: Chosen, id: String, layout: CustomChoice, scheme: ShuangpinScheme): Map<String, ImKeyboard> =
        after(AFTER_REPLACE, chosen, id, layout, scheme)

    private fun after(op: Int, chosen: Chosen, id: String, layout: CustomChoice?, scheme: ShuangpinScheme) = KeyPolicyDoor.ask(op) {
        chosen(chosen)
        text(id).scheme(scheme).custom(layout)
    }?.all { text()!! to keyboard()!! }.orEmpty().toMap()

    fun usedBy(chosen: Chosen, id: String): List<String> = KeyPolicyDoor.ask(USED_BY) {
        chosen(chosen)
        text(id)
    }?.all { text()!! }.orEmpty()

    /** [ImKeyboards.inUse]. */
    fun inUse(chosen: Chosen, scheme: ShuangpinScheme): List<CustomChoice> = KeyPolicyDoor.ask(IN_USE) {
        chosen(chosen)
        scheme(scheme)
    }?.all { text()!! }.orEmpty().map { id -> chosen.customs.values.first { it.id == id } }

    fun usableBy(layout: CustomChoice, scheme: ShuangpinScheme): List<String> =
        KeyPolicyDoor.ask(USABLE_BY) { scheme(scheme).custom(layout) }?.all { text()!! }.orEmpty()

    /** [ImKeyboards.typedWith]. */
    fun typedWith(im: String, chosen: Chosen, scheme: ShuangpinScheme): TypedWith = KeyPolicyDoor.ask(TYPED_WITH) {
        text(im).scheme(scheme).chosen(chosen)
    }?.run {
        TypedWith(Layout.entries[number()], scheme.takeIf { flag() }, if (flag()) all { text()!! } else null)
    } ?: TypedWith(Layout.TEXT, scheme.takeIf { im == InputMethodCatalog.SHUANGPIN })

    /** [ImKeyboards.shown]. */
    fun shown(im: String, chosen: Chosen, scheme: ShuangpinScheme, password: Boolean = false): Shown = KeyPolicyDoor.ask(SHOWN) {
        text(im).scheme(scheme).flag(password).chosen(chosen)
    }?.run { Shown(Layout.entries[number()], if (flag()) chosen.customOf(im) else null) } ?: Shown(Layout.TEXT)

    fun layoutOf(im: String, chosen: Chosen, scheme: ShuangpinScheme, password: Boolean = false): Layout = shown(im, chosen, scheme, password).layout

    /** [ImKeyboards.spellsWords]. */
    fun spellsWords(predictive: Boolean, suggests: Boolean, password: Boolean, address: Boolean): Boolean =
        KeyPolicyDoor.ask(SPELLS_WORDS) { flag(predictive).flag(suggests).flag(password).flag(address) }?.flag() == true

    // policy_door.rs's
    private const val CHOICES = 0
    private const val OWN_KEYBOARD = 1
    private const val CUSTOMS = 2
    private const val OFFERS = 3
    private const val EFFECTIVE = 4
    private const val FALLBACK = 5
    private const val AFTER_DELETE = 6
    private const val AFTER_REPLACE = 7
    private const val USED_BY = 8
    private const val IN_USE = 9
    private const val USABLE_BY = 10
    private const val TYPED_WITH = 11
    private const val SHOWN = 12
    private const val SPELLS_WORDS = 13
}

/** What a field makes of its keys, decided by the board crate, as ime-core's [PendingInputPolicy], [ShiftSeparator] and [AddressKeys]; on any thread. */
object RustKeyRules {
    /** [PendingInputPolicy.resolve]. */
    fun resolve(languageCode: String, hasPreedit: Boolean, address: Boolean): Resolution =
        KeyPolicyDoor.ask(RESOLVE) { text(languageCode).flag(hasPreedit).flag(address) }?.let { Resolution.entries[it.number()] } ?: Resolution.None

    /** [PendingInputPolicy.typesAsIs]; [reads] asked last. */
    fun typesAsIs(key: String, address: Boolean, reads: (Int) -> Boolean): Boolean =
        address && KeyPolicyDoor.ask(TYPES_AS_IS) { text(key) }?.flag() == true && !reads(key.codePointAt(0))

    /** [ShiftSeparator.on]. */
    fun shiftSeparates(shown: String, answered: String, composing: Boolean): Boolean =
        composing && KeyPolicyDoor.ask(SHIFT_SEPARATES) { text(shown).text(answered) }?.flag() == true

    /** Whether the letters show a `;` key. */
    fun semicolonKey(ime: String, scheme: ShuangpinScheme): Boolean = KeyPolicyDoor.ask(SEMICOLON) { text(ime).scheme(scheme) }?.flag() == true

    /** [AddressKeys.of]. */
    fun addressKeys(traits: EditorTraits): AddressKeys =
        KeyPolicyDoor.ask(ADDRESS) { flag(traits.isUri).flag(traits.isEmail) }?.let { AddressKeys.entries[it.number()] } ?: AddressKeys.NONE

    /** [AutoPairs.typesAsKey]: one character or a whole pair, which a key's text pairs as. */
    fun typesAsKey(text: String): Boolean = KeyPolicyDoor.ask(PAIRING) { text(text) }?.flag() == true

    /** [AutoPairs.isPair]. */
    fun isPair(text: String): Boolean = KeyPolicyDoor.ask(PAIRING) { text(text) }?.let { it.flag(); it.flag() } == true

    /**
     * The TextUtils CAP_MODE_ bits a sentence start is read with under 句首自动大写, the board's `english_field`: none in
     * a code field (password, URL, email), else [asked] (the text field's CAP flags), sentences where it asks none.
     */
    fun capsModes(capabilities: Long, asked: Int): Int = KeyPolicyDoor.ask(CAPS_MODES) { number(capabilities).number(asked) }?.number() ?: 0

    private const val CAPS_MODES = 29
    private const val RESOLVE = 14
    private const val TYPES_AS_IS = 15
    private const val SHIFT_SEPARATES = 16
    private const val SEMICOLON = 17
    private const val ADDRESS = 18
    private const val PAIRING = 19
}
