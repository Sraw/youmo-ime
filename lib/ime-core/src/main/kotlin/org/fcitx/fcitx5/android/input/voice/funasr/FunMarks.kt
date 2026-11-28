/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/** Fun-ASR writes punctuation; the polish tagger was trained on text without it. */
enum class FunMarks {
    /** Fun's marks dropped before the polish, which adds its own. */
    STRIP,

    /** Fun's marks kept, the polish only reading around them. */
    KEEP,
}
