/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.Uat
import org.junit.Rule
import org.junit.Test

/** uat/06-pinyin.md's 分词 cases, from B0. */
class PinyinSeparatorUatTest {
    @get:Rule
    val fileErrors = UserFileErrors()

    @Test
    @Uat("PY-310")
    fun aSeparatorShowsAtOnceAndOneIsEnough() = with(EngineReplay()) {
        type("xi'")
        expectPreedit("xi'")
        type("'")
        expectPreedit("xi'")
        backspace()
        expectPreedit("xi")
        type("'an")
        expectPreedit("xi'an")
        expectAmong("西安")
    }
}
