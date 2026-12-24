/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.learning

import org.fcitx.fcitx5.android.input.Contrast
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.theme.ThemeReader
import org.junit.Assert.assertEquals
import org.junit.Test
import java.io.File
import java.util.zip.ZipFile

/** What HarmonyOS and iPhone write 撤销 in (youmo-themes' notice_actions.tsv) is UndoChip's colour, in every built-in theme. */
class NoticeActionsTest {

    @Test
    fun theOtherPlatformsWriteItInTheSameColour() {
        val rows = File("../lib/engine-rs/themes/tests/notice_actions.tsv").readLines()
        assertEquals(rows, rows.map { row ->
            val (id, version) = row.split('\t')
            val pack = File("src/main/res/raw/builtin_theme_${id.replace('-', '_')}.theme")
            val text = if (pack.isFile) ZipFile(pack).use { it.getInputStream(it.getEntry("theme.xml")).bufferedReader().readText() }
            else File("../lib/keyboard-scene/src/commonMain/themes/$id.xml").readText()
            val colors = (ThemeReader.theme(text) as Parsed.Ok).value.variant(version == "dark").colors
            fun of(name: String) = colors.getValue(name).value
            "%s\t%s\t%08x".format(id, version, Contrast.legible(of("accentKey"), of("popupBackground"), of("popupText")))
        })
    }
}
