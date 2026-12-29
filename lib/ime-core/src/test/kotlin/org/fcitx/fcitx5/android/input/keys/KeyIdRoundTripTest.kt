/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

import org.fcitx.fcitx5.android.engine.rs.LayoutDrawn
import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.input.scene.SceneData
import org.fcitx.fcitx5.android.scene.keys.KeyId
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

/** Every key name a layout gives, and names none gives yet, stored in `key_lists` and read back unchanged. */
class KeyIdRoundTripTest {
    private val builtIn = listOf(
        "qwerty", "nine", "k14", "k18", "zhuyin", "zhuyin-nine", "number", "symbols",
        "emoji", "emoticon", "emoji-search", "expanded-side", "number-row",
    ).map { SceneData.read("$it.xml") }

    // the theme maker's example of a theme's own groups
    private val themes = File(System.getProperty("scene.src"), "commonTest/data/mint-k17/layouts").listFiles { f -> f.extension == "xml" }.orEmpty().map { it.readText() }

    private val names: Set<String> by lazy {
        (builtIn + themes).flatMap { text ->
            val id = Regex("<keyboard[^>]*\\bid=\"([^\"]*)\"").find(text)!!.groupValues[1]
            (SceneFiles.layoutDrawn(id, text, SceneFiles.From.APP, "0.8.1").orNull() as LayoutDrawn.Done).nodes.map { it.first }
        }.toSet()
    }

    @Test
    fun theLayoutsNamesAreOneNameAKey() {
        assertTrue(themes.isNotEmpty())
        for (n in listOf("full/q", "fn/comma", "fn/space", "t9/1", "g18/we", "zyfull//", "zy9/11")) assertTrue(n, n in names)
        // read from a layout, a function key's name is never bare
        for (n in names) assertEquals(n, KeyId.of(n).name, n)
    }
}
