/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2025-2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.input.popup

import android.annotation.SuppressLint
import android.icu.lang.UCharacter
import android.icu.lang.UProperty
import android.icu.text.UnicodeSet
import android.os.Build
import android.text.TextPaint
import androidx.annotation.VisibleForTesting
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.data.prefs.ManagedPreferenceEnum
import org.fcitx.fcitx5.android.engine.rs.RustPickerPopups
import java.util.concurrent.ConcurrentHashMap

object EmojiModifier {

    enum class SkinTone(val value: String, override val stringRes: Int) : ManagedPreferenceEnum {
        Default("", R.string.emoji_skin_tone_none),
        Type_1_2("🏻", R.string.emoji_skin_tone_type_1_2),
        Type_3("🏼", R.string.emoji_skin_tone_type_3),
        Type_4("🏽", R.string.emoji_skin_tone_type_4),
        Type_5("🏾", R.string.emoji_skin_tone_type_5),
        Type_6("🏿", R.string.emoji_skin_tone_type_6)
    }

    private val DefaultTextPaint by lazy {
        TextPaint()
    }

    private val RGIEmojiSet by lazy {
        @SuppressLint("NewApi")
        UnicodeSet("[:RGI_Emoji:]").freeze()
    }

    // each asked of the font once: it does not change while the process lives
    private val asked = ConcurrentHashMap<String, Boolean>()

    @VisibleForTesting
    internal val askedCount get() = asked.size

    /** On the main thread. */
    fun isValidEmoji(emoji: String): Boolean = asked.getOrPut(emoji) { isValidEmoji(emoji, DefaultTextPaint) }

    /** Off the main thread, so that the panel asks nothing as it opens. */
    fun askAhead(emoji: Collection<String>) {
        val valid = validator()
        for (e in emoji) asked.getOrPut(e) { valid(e) }
    }

    private fun isValidEmoji(emoji: String, paint: TextPaint): Boolean {
        // UProperty.RGI_EMOJI is available on 34+
        if (Build.VERSION.SDK_INT >= Build.VERSION_CODES.UPSIDE_DOWN_CAKE) {
            if (!RGIEmojiSet.contains(emoji)) return false
        }
        return paint.hasGlyph(emoji)
    }

    /** A paint of its own, for another thread than the main one's: a paint is not shared safely. */
    fun validator(): (String) -> Boolean {
        val paint = TextPaint()
        return { isValidEmoji(it, paint) }
    }

    // by this device's ICU: Rust's newer table would offer tones Android 10 never did (👪, 🤝), and its font takes them for glyphs
    private fun takesTones(emoji: String) = emoji.codePoints().anyMatch { UCharacter.hasBinaryProperty(it, UProperty.EMOJI_MODIFIER_BASE) }

    fun getPreferredTone(emoji: String, tone: SkinTone): String =
        if (takesTones(emoji)) RustPickerPopups.preferredTone(emoji, tone.ordinal, ::isValidEmoji) else emoji

    fun produceSkinTones(emoji: String, excludeTone: SkinTone): Array<String>? =
        if (takesTones(emoji)) RustPickerPopups.otherTones(emoji, excludeTone.ordinal, ::isValidEmoji) else null
}
