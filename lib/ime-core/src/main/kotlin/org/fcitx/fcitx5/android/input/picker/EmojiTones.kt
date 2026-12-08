/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.picker

/**
 * An emoji in another skin tone. [base], [presentation]: the code point's `Emoji_Modifier_Base` and `Emoji_Presentation`;
 * [valid]: whether it draws as one emoji.
 */
class EmojiTones(private val base: (Int) -> Boolean, private val presentation: (Int) -> Boolean, private val valid: (String) -> Boolean) {

    /** [emoji] in [tone] (of [TONES]), or itself where that is none. */
    fun preferred(emoji: String, tone: String): String {
        val (codePoints, modifiable) = codePoints(emoji)
        if (tone.isEmpty() || !isModifiable(modifiable)) return emoji
        val candidate = build(codePoints, modifiable, tone)
        return if (valid(candidate)) candidate else emoji
    }

    /** A long press's: every tone but [excluded], what the panel shows; null for none. */
    fun others(emoji: String, excluded: String): Array<String>? {
        val (codePoints, modifiable) = codePoints(emoji)
        if (!isModifiable(modifiable)) return null
        val candidates = TONES.filter { it != excluded }.map { build(codePoints, modifiable, it) }.filter(valid)
        return if (candidates.isEmpty()) null else candidates.toTypedArray()
    }

    private fun isModifiable(modifiable: BooleanArray): Boolean {
        val sum = modifiable.count { it }
        // bail if too crowded
        // eg. https://emojipedia.org/family-man-medium-light-skin-tone-woman-medium-light-skin-tone-girl-medium-light-skin-tone-boy-medium-light-skin-tone
        return sum == 1 || sum == 2
    }

    private fun codePoints(emoji: String): Pair<IntArray, BooleanArray> {
        val codePoints = emoji.codePoints().toArray()
        val modifiable = BooleanArray(codePoints.size) { base(codePoints[it]) }
        if (codePoints contentEquals HOLDING_HANDS) modifiable[2] = false
        return codePoints to modifiable
    }

    private fun build(codePoints: IntArray, modifiable: BooleanArray, tone: String): String = buildString {
        var i = 0
        while (i < codePoints.size) {
            appendCodePoint(codePoints[i])
            if (modifiable[i]) {
                append(tone)
                // a tone makes it an emoji already
                if (tone.isNotEmpty() && codePoints.getOrNull(i + 1) == VARIATION_SELECTOR_16 && !presentation(codePoints[i])) i++
            }
            i++
        }
    }

    companion object {
        /** None first. */
        val TONES = listOf("", "🏻", "🏼", "🏽", "🏾", "🏿")

        private const val VARIATION_SELECTOR_16 = 0xFE0F

        /** 🧑‍🤝‍🧑: its `U+1F91D` (🤝) takes no tone. */
        private val HOLDING_HANDS = intArrayOf(0x1F9D1, 0x200D, 0x1F91D, 0x200D, 0x1F9D1)
    }
}
