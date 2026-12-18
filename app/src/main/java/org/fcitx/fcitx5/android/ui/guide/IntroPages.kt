/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.guide

import androidx.annotation.DrawableRes
import androidx.annotation.StringRes
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.guide.GuideFeature
import org.fcitx.fcitx5.android.guide.GuidePage
import org.fcitx.fcitx5.android.guide.Intro

/** A feature page: its picture ([drawable], a night one beside it), words, the picture told aloud, and whom it is for. */
data class FeaturePage(
    val id: String,
    @DrawableRes val drawable: Int,
    @StringRes val title: Int,
    @StringRes val body: Int,
    @StringRes val alt: Int,
    val feature: GuideFeature = GuideFeature.EVERYONE,
)

/**
 * The guide's feature pages and each version's intro. A version's pages, once out in a test build, never change: those who
 * saw it would never see them again. Its order is the versions', none read from a version name (a dev build's is git's).
 */
object IntroPages {

    val PAGES: List<FeaturePage> = listOf(
        FeaturePage(
            "stroke_filter", R.drawable.intro_stroke_filter, R.string.intro_stroke_filter_title, R.string.intro_stroke_filter_body,
            R.string.intro_stroke_filter_alt, GuideFeature.STROKE_FILTER,
        ),
        FeaturePage("chaizi", R.drawable.intro_chaizi, R.string.intro_chaizi_title, R.string.intro_chaizi_body, R.string.intro_chaizi_alt, GuideFeature.PINYIN_CHAIZI),
        // the 26 keys' picture on purpose: it shows U and the parts giving 犇; how this keyboard types the U is in the words
        FeaturePage(
            "chaizi_keys", R.drawable.intro_chaizi, R.string.intro_chaizi_title, R.string.intro_chaizi_keys_body,
            R.string.intro_chaizi_alt, GuideFeature.PINYIN_CHAIZI_KEYS,
        ),
        // the guide's 拆字 for whom pinyin's is not: 0.7.0's picture, the guide's words
        FeaturePage(
            "chaizi_sp", R.drawable.intro_sp_chaizi, R.string.intro_chaizi_sp_title, R.string.intro_chaizi_sp_body,
            R.string.intro_chaizi_sp_alt, GuideFeature.SHUANGPIN_CHAIZI,
        ),
        FeaturePage("swipe_keys", R.drawable.intro_swipe_keys, R.string.intro_swipe_keys_title, R.string.intro_swipe_keys_body, R.string.intro_swipe_keys_alt),
        FeaturePage("long_phrase", R.drawable.intro_long_phrase, R.string.intro_long_phrase_title, R.string.intro_long_phrase_body, R.string.intro_long_phrase_alt),
        FeaturePage("voice_fun", R.drawable.intro_voice_fun, R.string.intro_voice_fun_title, R.string.intro_voice_fun_body, R.string.intro_voice_fun_alt),
        FeaturePage(
            "sp_chaizi", R.drawable.intro_sp_chaizi, R.string.intro_sp_chaizi_title, R.string.intro_sp_chaizi_body,
            R.string.intro_sp_chaizi_alt, GuideFeature.SHUANGPIN_CHAIZI,
        ),
        // the 26 keys' picture on purpose: it shows U and the parts giving 犇; how this keyboard types the U is in the words
        FeaturePage(
            "keys_chaizi", R.drawable.intro_chaizi, R.string.intro_keys_chaizi_title, R.string.intro_keys_chaizi_body,
            R.string.intro_chaizi_alt, GuideFeature.PINYIN_CHAIZI_KEYS,
        ),
        FeaturePage(
            "expanded_zones", R.drawable.intro_expanded_zones, R.string.intro_expanded_zones_title, R.string.intro_expanded_zones_body,
            R.string.intro_expanded_zones_alt, GuideFeature.STROKE_FILTER,
        ),
    )

    /** The full guide's feature pages, in order. */
    val GUIDE: List<String> = listOf("stroke_filter", "chaizi", "swipe_keys")

    /** Shown in a guide or intro page's place to whom it is not for. */
    val STAND_INS: Map<String, String> = mapOf("chaizi" to "chaizi_keys", "chaizi_keys" to "chaizi_sp", "sp_chaizi" to "keys_chaizi")

    /** Each version's intro, old to new; a version with no large change has none. */
    val INTROS: List<Pair<String, List<String>>> = listOf(
        "0.7.0" to listOf("long_phrase", "voice_fun", "sp_chaizi"),
        "0.8.0" to listOf("expanded_zones"),
    )

    val newest: String get() = INTROS.last().first

    fun page(id: String): FeaturePage? = PAGES.firstOrNull { it.id == id }

    fun guide(): List<GuidePage> = GUIDE.map(::guidePage)

    private fun guidePage(id: String): GuidePage = GuidePage(id, PAGES.first { it.id == id }.feature, STAND_INS[id]?.let(::guidePage))

    fun intros(): List<Intro> = INTROS.map { (version, ids) -> Intro(version, ids.map(::guidePage)) }

    /** A version's intro opened from 关于: each page and what stands in for it, as every user may have seen theirs. */
    fun whole(version: String?): List<String> = intros().firstOrNull { it.version == version }?.pages.orEmpty().flatMap { it.ids }.distinct()
}
