/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn

import org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters
import org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys

/** What was typed, as learning tells it apart: the keyboard's [kind] (see [Kinds]) and the [keys] pressed. */
data class Code(val kind: String, val keys: String) {
    override fun toString() = "$kind:$keys"
}

/**
 * The kinds of [Code], stored in the log: never rename one, or every row under it is orphaned. A 双拼
 * scheme by its libime config name (`EngineSettings.SCHEMES`), the nine keys by their letters
 * ([org.fcitx.fcitx5.android.engine.pinyin.NineKeyLetters.tag]).
 */
object Kinds {
    const val FULL = "qp"
    const val HANDWRITING = "hw"
    /** 联想 picked, in any input method: keyed by the word it follows, by text, never pinyin's order. */
    const val PREDICTION = "pred"
    private const val TABLE = "tb:"
    private const val SHUANGPIN = "sp:"
    private const val KEYS = "qk:"
    private const val SHUANGPIN_KEYS = "spk:"

    /** Zhuyin keyboards (注音九键, 大千): their key codes ([org.fcitx.fcitx5.android.engine.pinyin.ZhuyinKeys]), a kind each. */
    const val ZHUYIN_NINE = "zy:nine"
    const val ZHUYIN_DACHEN = "zy:dachen"

    /** Zhuyin keys are symbols, filed by the code itself as 双拼's are. */
    fun isZhuyin(kind: String) = kind.startsWith("zy:")

    fun shuangpin(scheme: String) = "$SHUANGPIN$scheme"
    fun nineKeys(layout: String) = "t9:$layout"
    fun nineKeysMultiTap(layout: String) = "t9m:$layout"

    /** A grouped keyboard's keys, [tag] its groups (NineKeyLetters.tag, `qw,er,…,m` for 14 keys): apart from qp and t9. */
    fun keys(tag: String) = "$KEYS$tag"

    /** 双拼 on any keyboard ([shuangpin], [shuangpinKeys]). */
    fun isShuangpin(kind: String) = kind.startsWith(SHUANGPIN) || kind.startsWith(SHUANGPIN_KEYS)

    /** Null for a non-双拼 kind. */
    fun shuangpinScheme(kind: String): String? = when {
        kind.startsWith(SHUANGPIN_KEYS) -> kind.removePrefix(SHUANGPIN_KEYS).substringBefore(':')
        kind.startsWith(SHUANGPIN) -> kind.removePrefix(SHUANGPIN)
        else -> null
    }

    /** For a [keys] or [shuangpinKeys] kind, or a table's on keys of several letters; null for others. */
    fun keysTag(kind: String): String? = when {
        kind.startsWith(KEYS) -> kind.removePrefix(KEYS)
        // no scheme's name (EngineSettings.SCHEMES), input method's nor tag has a colon
        kind.startsWith(SHUANGPIN_KEYS) || kind.startsWith(TABLE) -> kind.substringAfter(':').substringAfter(':', "").ifEmpty { null }
        else -> null
    }

    /**
     * The grouped keyboard a [keys], [shuangpinKeys] or table's kind was typed on, to show its codes as letters
     * (`bn ui`): a `qk:` or `tb:` kind's [NineKeyLetters.filedAs], a `spk:` kind's
     * [NineKeyLetters.grouped] (its nine keys' groups are a built-in keyboard) or filedAs; null for others.
     */
    fun keysOf(kind: String): NineKeyLetters? = keysTag(kind)?.let { tag ->
        (if (kind.startsWith(SHUANGPIN_KEYS)) NineKeyLetters.grouped(tag) else null) ?: NineKeyLetters.filedAs(tag)
    }

    /** The keyboard of [code]: a layout's own groups may be written as 双拼's nine keys are filed, and its codes are others. */
    fun keysOf(code: Code): NineKeyLetters? = keysOf(code.kind)?.let { k ->
        if (k !== NineKeyLetters.NINE_SP || code.keys.any(k::isCode)) k else NineKeyLetters.filedAs(k.tag())
    }

    /** [code]'s keys as the user reads them: a grouped keyboard's as letters ([keysOf]), zhuyin's as symbols and tone marks, else as stored (private-use codes are blank in most fonts). */
    fun shownKeys(code: Code): String = when (code.kind) {
        ZHUYIN_NINE -> ZhuyinKeys.shown(code.keys, grouped = true)
        ZHUYIN_DACHEN -> ZhuyinKeys.shown(code.keys, grouped = false)
        else -> keysOf(code)?.shown(code.keys) ?: code.keys
    }

    /** A zhuyin code with a tone, written before 0.6.3 (`PressedKeys.keyOf` files none since): kept, never looked up. */
    fun readNoMore(code: Code): Boolean = isZhuyin(code.kind) && code.keys.any { ZhuyinKeys.toneOf(it) > 0 }

    fun table(im: String) = "$TABLE$im"

    /** The input method of a [table] kind, on keys of several letters or not; null for others. */
    fun tableOf(kind: String): String? = if (kind.startsWith(TABLE)) kind.removePrefix(TABLE).substringBefore(':') else null
}
