/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.look

/** A theme 3.0 look as a theme 4.0: what the app asks of it apart from its xml, which the Rust engine makes. */
object LookTheme {

    fun colors(p: Palette): List<Pair<String, Int>> = listOf(
        "background" to p.backgroundColor,
        "bar" to p.barColor,
        "keyboard" to p.keyboardColor,
        "key" to p.keyBackgroundColor,
        "keyText" to p.keyTextColor,
        "candidateText" to p.candidateTextColor,
        "candidateLabel" to p.candidateLabelColor,
        "candidateComment" to p.candidateCommentColor,
        "altKey" to p.altKeyBackgroundColor,
        "altKeyText" to p.altKeyTextColor,
        "accentKey" to p.accentKeyBackgroundColor,
        "accentKeyText" to p.accentKeyTextColor,
        "keyPressHighlight" to p.keyPressHighlightColor,
        "keyShadow" to p.keyShadowColor,
        "popupBackground" to p.popupBackgroundColor,
        "popupText" to p.popupTextColor,
        "spaceBar" to p.spaceBarColor,
        "divider" to p.dividerColor,
        "clipboardEntry" to p.clipboardEntryColor,
        "genericActiveBackground" to p.genericActiveBackgroundColor,
        "genericActiveForeground" to p.genericActiveForegroundColor,
        "keyBorder" to p.keyBorderColor,
        "keyHint" to p.keyHintColor,
        "toolbarIcon" to p.toolbarIconColor,
    )

    /** At most what a theme's `name=` takes, no surrogate pair cut in two. */
    fun themeName(name: String): String {
        val cut = name.take(MAX_NAME)
        return (if (name.length > MAX_NAME && cut.last().isHighSurrogate()) cut.dropLast(1) else cut).ifBlank { UNNAMED }
    }

    private const val MAX_NAME = 64
    private const val UNNAMED = "theme"

    const val KEY_FONT = "key"

    const val CANDIDATE_FONT = "candidate"

    fun candidateFont(text: Text): Pair<String, Int>? =
        if (text.candidateFont == null && text.candidateWeight == LookDefaults.TEXT.candidateWeight) null
        else (if (text.candidateFont != null) CANDIDATE_FONT else "system") to text.candidateWeight

    /** Past a theme file's most when single keys' faces all differ. */
    const val MAX_STYLES = 100 + 10 * Keys.MAX_OVERRIDES
}
