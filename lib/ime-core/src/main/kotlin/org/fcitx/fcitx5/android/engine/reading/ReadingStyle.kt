/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.reading

/** What 候选词注音 shows per candidate character: nothing, toned pinyin, or zhuyin. */
enum class ReadingStyle(val key: String) {
    OFF("Off"),
    PINYIN("Pinyin"),
    ZHUYIN("Zhuyin");

    companion object {
        /** Anything unknown is [OFF]. */
        fun of(key: String?): ReadingStyle = entries.firstOrNull { it.key == key } ?: OFF
    }
}
