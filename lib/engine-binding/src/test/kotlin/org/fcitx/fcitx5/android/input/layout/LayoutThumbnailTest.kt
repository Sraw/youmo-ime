/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.fcitx.fcitx5.android.scene.look.KeyKind
import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class LayoutThumbnailTest {
    private val dir = File(System.getProperty("scene.src"), "commonMain/layouts")
    private val boards = dir.listFiles()!!.filter { it.name.endsWith(".xml") }.associate { it.name.removeSuffix(".xml") to it.readText() }

    private fun own(id: String) = boards.getValue(id).replaceFirst("id=\"$id\"", "id=\"my-$id\" based-on=\"$id\"")

    @Test
    fun aLayoutsKeysInLittleAreWhereTheEngineBuildsThem() {
        for (id in listOf("qwerty", "k18", "nine", "number", "symbols")) {
            val layout = LayoutImport.layout(own(id))!!
            val fragments = layout.parts.filterIsInstance<Include>()
                .associate { it.src to (LayoutReader.fragment(boards.getValue(it.src)) as Parsed.Ok).value }
            val cells = LayoutThumbnail.cells(layout, fragments)
            assertTrue(id, cells.isNotEmpty())
            assertTrue(id, cells.all { it.left >= 0f && it.top >= 0f && it.right <= 1.001f && it.bottom <= 1.001f && it.left < it.right && it.top < it.bottom })
        }
        val qwerty = LayoutThumbnail.cells(LayoutImport.layout(own("qwerty"))!!, emptyMap())
        assertEquals(26, qwerty.count { it.kind == KeyKind.Letter && it.top < 0.75f })
        assertEquals(1, qwerty.count { it.kind == KeyKind.Space })
        assertEquals(1, qwerty.count { it.kind == KeyKind.Enter })
    }
}
