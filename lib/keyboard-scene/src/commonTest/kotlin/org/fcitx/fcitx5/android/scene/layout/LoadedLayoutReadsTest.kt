/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.testData
import kotlin.test.Test
import kotlin.test.assertEquals

/** A keyboard shown on a user's layout checks it first, on the main thread: it reads the board it is based on, not all the app's. */
class LoadedLayoutReadsTest {
    private val boards = listOf("qwerty", "k14", "k18", "luan17", "nine", "zhuyin", "zhuyin-nine", "number", "symbols")

    private fun sources() = LayoutCheck.Sources(boards.associateWith { testData("$it.xml") }, mapOf("grouped-bottom" to testData("grouped-bottom.xml")))

    private fun own(id: String, change: (String) -> String = { it }) =
        (LayoutReader.layout(change(testData("$id.xml").replaceFirst("id=\"$id\"", "id=\"my-$id\" based-on=\"$id\""))) as Parsed.Ok).value

    @Test
    fun aLayoutOfItsBasesKeysReadsItsBaseAlone() {
        for (id in boards) {
            val sources = sources()
            assertEquals(emptyList(), LayoutCheck.loaded(own(id), sources, "99"), id)
            assertEquals(1, sources.boardsRead, id)
        }
    }

    // a name no board has is known only once all were read
    @Test
    fun aNameOfNoBoardIsFoundOut() {
        val sources = sources()
        val found = LayoutCheck.loaded(own("qwerty") { it.replaceFirst("send=\"q\" shortcut=\"full/q\"", "send=\"q\" shortcut=\"full/nokey\"") }, sources, "99")
        assertEquals(listOf("name-prefix"), found.map { it.key })
        assertEquals(boards.size, sources.boardsRead)
    }
}
