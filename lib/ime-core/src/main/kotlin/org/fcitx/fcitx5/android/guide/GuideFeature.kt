/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.input.keyboard.CustomChoice
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards

/** Who a guide or intro page is for, as docs/pinyin.md says each feature is typed. */
enum class GuideFeature {
    EVERYONE,

    /** 笔画筛选. */
    STROKE_FILTER,

    /** 拆字 in full pinyin: a keyboard typing letters one by one (zhuyin types its own codes, no `u`). */
    PINYIN_CHAIZI,

    /** 拆字 in full pinyin on grouped keys (nine, 14, 18, a layout's own): the key list's U. */
    PINYIN_CHAIZI_KEYS,

    /** 双拼拆字: every keyboard of 双拼's, 乱序17's too. */
    SHUANGPIN_CHAIZI;

    fun availableTo(im: String, chosen: ImKeyboards.Chosen, scheme: ShuangpinScheme): Boolean = when (this) {
        EVERYONE -> true
        STROKE_FILTER -> InputMethodCatalog.filtersByStrokes(im)
        PINYIN_CHAIZI -> im == InputMethodCatalog.PINYIN && ImKeyboards.layoutOf(im, chosen, scheme) == ImKeyboards.Layout.TEXT
        PINYIN_CHAIZI_KEYS -> im == InputMethodCatalog.PINYIN && ImKeyboards.layoutOf(im, chosen, scheme) in GROUPED
        SHUANGPIN_CHAIZI -> im == InputMethodCatalog.SHUANGPIN
    }

    /** [im] typed on [keyboard]; [custom] the user's layout where it is [ImKeyboard.CUSTOM]. */
    fun availableTo(im: String, keyboard: ImKeyboard, scheme: ShuangpinScheme, custom: CustomChoice? = null): Boolean {
        val slot = ImKeyboards.slot(im)
        val chosen = ImKeyboards.Chosen(
            pinyin = if (im == InputMethodCatalog.PINYIN) keyboard else ImKeyboard.FULL,
            shuangpin = if (im == InputMethodCatalog.SHUANGPIN) keyboard else ImKeyboard.FULL,
            layouts = custom?.let { mapOf(slot to it.id) }.orEmpty(),
            customs = custom?.let { mapOf(it.id to it) }.orEmpty(),
        )
        return availableTo(im, chosen, scheme)
    }

    /** One input method in [uses] that has it is enough. */
    fun availableTo(uses: Uses): Boolean = this == EVERYONE || uses.ims.any { availableTo(it, uses.chosen, uses.scheme) }

    private companion object {
        val GROUPED = setOf(ImKeyboards.Layout.PINYIN_NINE, ImKeyboards.Layout.PINYIN14, ImKeyboards.Layout.PINYIN18)
    }
}

/** The input methods a user types with, their keyboards and 双拼's scheme. */
data class Uses(
    val ims: List<String>,
    val chosen: ImKeyboards.Chosen = ImKeyboards.Chosen(),
    val scheme: ShuangpinScheme = ShuangpinScheme.XIAOHE,
)

/** A page: [id] names its picture and words (the app's); [orElse] is shown in its place to whom [feature] is not for. */
data class GuidePage(val id: String, val feature: GuideFeature = GuideFeature.EVERYONE, val orElse: GuidePage? = null) {

    /** This page, or what stands in for it, for [uses]; null for none. */
    fun shownTo(uses: Uses): GuidePage? = if (feature.availableTo(uses)) this else orElse?.shownTo(uses)

    /** Its id and those that may stand in for it, in order. */
    val ids: List<String> get() = generateSequence(this) { it.orElse }.map { it.id }.toList()

    companion object {
        fun shownTo(pages: List<GuidePage>, uses: Uses): List<GuidePage> = pages.mapNotNull { it.shownTo(uses) }
    }
}

/** A version's intro, [version] as `intro_seen` holds it. */
data class Intro(val version: String, val pages: List<GuidePage>) {
    fun shownTo(uses: Uses): Intro = copy(pages = GuidePage.shownTo(pages, uses))
}
