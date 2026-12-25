/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboard
import org.fcitx.fcitx5.android.input.keyboard.ImKeyboards

/** The guide's 选中文输入法: [ims] ticked in the order ticked, pinyin's [keyboard], 双拼's [scheme] (its config name). */
data class ImPicks(val ims: List<String>, val keyboard: ImKeyboard, val scheme: String) {

    /** What the user has now: the enabled list, every input method in it, pinyin's keyboard and 双拼's scheme. */
    data class Now(val enabled: List<String>, val keyboard: ImKeyboard, val scheme: String) {

        /** For the version intros: [chosen] the keyboards as set (pinyin's is [keyboard]). */
        fun uses(chosen: ImKeyboards.Chosen): Uses = Uses(enabled, chosen, schemeOf(scheme))
    }

    /** What to write; null for each left as it was. */
    data class Change(val enabled: List<String>?, val keyboard: ImKeyboard?, val scheme: String?)

    /** Ticked last, or taken off with the later ones moved up. */
    fun toggle(im: String): ImPicks = copy(ims = if (im in ims) ims - im else ims + im)

    /** ①②③: 1 for the first ticked, null for one not ticked. */
    fun number(im: String): Int? = ims.indexOf(im).takeIf { it >= 0 }?.plus(1)

    /** Whom the guide's feature pages are for: as ticked; none ticked keeps [now]'s, as nothing is written then. */
    fun uses(now: Now, chosen: ImKeyboards.Chosen): Uses {
        if (ims.isEmpty()) return now.uses(chosen)
        val pinyin = if (InputMethodCatalog.PINYIN in ims && keyboard != ImKeyboard.CUSTOM) chosen.copy(pinyin = keyboard) else chosen
        return Uses(ims, pinyin, schemeOf(if (InputMethodCatalog.SHUANGPIN in ims) scheme else now.scheme))
    }

    companion object {
        // which keyboards an own one takes is asked by its id: its `;` says nothing here
        private fun schemeOf(name: String) = EngineSettings.SCHEMES[name]
            ?: if (EngineSettings.isOwnScheme(name)) ShuangpinScheme.own(name, semicolon = false) else ShuangpinScheme.XIAOHE

        /** The page's rows: the Chinese input methods, as the input method list orders them. */
        val LISTED: List<String> = InputMethodCatalog.LISTED.filter { it.chinese }.map { it.name }

        /** Pinyin's keyboards offered: the app's own, never a layout of the user's. */
        fun keyboards(rules: ImKeyboards.Rules): List<ImKeyboard> = rules.choices(InputMethodCatalog.PINYIN, EngineSettings.SCHEMES.getValue(EngineSettings.XIAOHE)) - ImKeyboard.CUSTOM

        fun of(now: Now): ImPicks = ImPicks(now.enabled.filter { it in LISTED }, now.keyboard, now.scheme)

        /**
         * Null with nothing to write: none ticked, or nothing changed. A list changed is the ticked in their order, then those
         * this page does not list as they were (English, one added meanwhile); a keyboard or scheme only for one ticked.
         */
        fun after(initial: Now, picks: ImPicks): Change? {
            if (picks.ims.isEmpty()) return null
            // ticks as they were leave the list alone, English first included
            val enabled = if (picks.ims == of(initial).ims) null else (picks.ims + initial.enabled.filter { it !in LISTED }).takeIf { it != initial.enabled }
            val keyboard = picks.keyboard.takeIf { InputMethodCatalog.PINYIN in picks.ims && it != initial.keyboard }
            val scheme = picks.scheme.takeIf { InputMethodCatalog.SHUANGPIN in picks.ims && it != initial.scheme }
            return Change(enabled, keyboard, scheme).takeIf { enabled != null || keyboard != null || scheme != null }
        }
    }
}
