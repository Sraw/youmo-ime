/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.ui.search.SettingsSearch
import org.fcitx.fcitx5.android.ui.search.SettingsSearch.Entry
import org.fcitx.fcitx5.android.ui.search.SettingsSearch.Kind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test

class RustSettingsSearchTest {

    private val entries = listOf(
        Entry("按键音量", "", listOf("按键"), "a", "a"),
        Entry("振动", "", emptyList(), "b", "b", keywords = listOf("按键震动")),
        Entry("按键", "", emptyList(), "c", "c", Kind.PAGE),
        Entry("长按延迟", "", listOf("按键"), "d", "d", demoted = true),
        Entry("高", "", listOf("键盘高度"), "e", "e", Kind.VALUE),
        Entry("Glide Typing", "滑行输入", emptyList(), "f", "f", Kind.COMMAND),
        Entry("Glide Typing", "", emptyList(), "g", "f"),
    )

    @Test
    fun findsWhatKotlinFinds() {
        val rust = RustSettingsSearch(entries)
        val kotlin = SettingsSearch(entries)
        for (q in listOf("按键", "按键震动", "键盘高度", "高", "ＧＬＩＤＥ　typing", "滑行", " 　", "无")) {
            assertEquals(q, kotlin.find(q), rust.find(q))
        }
        assertEquals(kotlin.find("按键", 2), rust.find("按键", 2))
    }

    @Test
    fun aResultIsTheEntryGiven() {
        val found = RustSettingsSearch(entries).find("振动").single()
        assertSame(entries[1], found.entry)
    }

    @Test
    fun aLabelWorthAValueAsKotlinSays() {
        for (l in listOf("关", "Up", "1.5", "跟随系统", "中等", "Low", "", " 高 ")) {
            assertEquals(l, SettingsSearch.isWorthAValue(l), RustSettingsSearch.isWorthAValue(l))
        }
    }
}
