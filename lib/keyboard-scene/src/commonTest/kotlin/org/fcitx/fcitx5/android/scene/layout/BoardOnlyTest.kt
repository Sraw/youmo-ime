/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.Fixtures.ok
import org.fcitx.fcitx5.android.scene.testData
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

// 展开候选's bar's flags and actions: told where written elsewhere, the bar checked in each form the app draws it in
class BoardOnlyTest {
    private val sources = LayoutCheck.Sources(
        listOf("expanded-bottom", "expanded-side", "nine", "qwerty").associateWith { testData("$it.xml") },
        mapOf("grouped-bottom" to testData("grouped-bottom.xml")),
    )

    private fun own(id: String) = testData("$id.xml").replaceFirst("id=\"$id\"", "id=\"my-$id\" based-on=\"$id\"")

    private val qwerty = own("qwerty")

    private fun withRow(keys: String, board: String = qwerty) = board.replace("</keyboard>", "<row>$keys</row>\n</keyboard>")

    @Test
    fun theBarsFlagsAndActionsOnAnotherBoardAreTold() {
        val nine = own("nine").replace("</keyboard>", "<row when=\"filter-tones\"><key id=\"t1\" label=\"ˉ\" send=\"action:tone-1\" width=\"90\"/></row>\n</keyboard>")
        val r = LayoutCheck.check(nine, sources, "0.6.3")
        assertEquals(emptyList(), r.errors)
        assertEquals(listOf(LayoutCheck.Finding(0, "expanded-bottom")), r.warnings.filter { it.key == "expanded-bottom" })
        assertEquals("0.7.3", r.minApp)
        val pressed = withRow("<key id=\"fc\" kind=\"function\" label=\"×\" send=\"action:filter-clear\"/>", own("nine"))
        assertTrue(LayoutCheck.check(pressed, sources, "0.6.3").warnings.any { it.key == "expanded-bottom" })
        assertTrue(LayoutCheck.check(own("nine"), sources, "0.6.3").warnings.none { it.key == "expanded-bottom" })
    }

    @Test
    fun theBarIsCheckedWithItsTonesAndWithItsStrokes() {
        val bar = LayoutCheck.scenes(LayoutReader.layout(testData("expanded-bottom.xml")).ok(), listOf("pinyin"), emptyList())
        val tones = bar.filter { it.name.endsWith(" tones") }
        val strokes = bar.filter { it.name.endsWith(" strokes") }
        assertTrue(tones.isNotEmpty() && tones.size == strokes.size)
        assertTrue(tones.all { it.env.input.filterTones && it.env.input.filterKinds && !it.env.input.filterSingles })
        assertTrue(strokes.all { !it.env.input.filterTones && it.env.input.filterSingles })
        assertTrue(LayoutCheck.scenes(LayoutReader.layout(qwerty).ok(), listOf("pinyin"), emptyList()).none { it.env.input.filterKinds })
    }
}
