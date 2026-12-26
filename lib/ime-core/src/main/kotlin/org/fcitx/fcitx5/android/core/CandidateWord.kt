/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */

package org.fcitx.fcitx5.android.core

data class CandidateWord @JvmOverloads constructor(
    val label: String,
    val text: String,
    val comment: String,
    val spaceBetweenComment: Boolean = true,
    /** 候选词注音: one string per code point of [text], empty for one shown none; empty for none at all. */
    val readings: List<String> = emptyList(),
    /** Of variables: what it says now. A pick still names it by [text]. */
    val now: Now? = null,
) {
    /** [template] the variables text it is filled in from. */
    data class Now(val text: String, val template: String)

    /** As drawn and read out. */
    val shown: String get() = now?.text ?: text

    fun textWithComment(): String {
        return buildString {
            append(shown)
            if (comment.isNotBlank()) {
                if (spaceBetweenComment) {
                    append(" ")
                }
                append(comment)
            }
        }
    }

    companion object {
        val Empty = CandidateWord("", "", "", false)
    }
}
