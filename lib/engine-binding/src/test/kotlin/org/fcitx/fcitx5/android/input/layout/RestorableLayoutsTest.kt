/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.layout

import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.scene.Parsed
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Test
import java.io.File

class RestorableLayoutsTest {
    private val boards = File(System.getProperty("scene.src"), "commonMain/layouts").listFiles()!!.associate { it.nameWithoutExtension to it.readText() }

    private fun restorable(name: String, bytes: ByteArray) = CustomLayoutFiles.restorable(
        name, bytes, { (SceneFiles.layoutRead(it).orNull() as? Parsed.Ok)?.value }, { SceneFiles.layoutCheck(it, "0.6.1", strict = false).orNull() },
    )

    private fun restorable(name: String, text: String) = restorable(name, text.toByteArray())

    // the app's 26 keys made a layout of one's own of [id]
    private fun own(id: String) = boards.getValue("qwerty").replaceFirst("id=\"qwerty\"", "id=\"$id\" based-on=\"qwerty\"")

    @Test
    fun aBackupsFileIsRestoredOnlyAsTheLayoutItsNameSays() {
        assertTrue(restorable("mine.xml", own("mine")))
        assertTrue("a byte-order mark", restorable("mine.xml", "\uFEFF" + own("mine")))
        assertFalse("renamed in the zip", restorable("other.xml", own("mine")))
        assertFalse("not a layout's name", restorable("../mine.xml", own("mine")))
        assertFalse("not read", restorable("mine.xml", "<keyboard"))
        assertFalse("not UTF-8", restorable("mine.xml", byteArrayOf(0xff.toByte(), 0xfe.toByte())))
        val big = own("mine").replace("</keyboard>", "<!--" + "x".repeat(CustomLayoutFiles.MAX_BYTES.toInt()) + "--></keyboard>")
        assertFalse("too big", restorable("mine.xml", big))
        // what the strict check only refuses is taken, what would break the list or a key's name is not
        assertTrue("a name of hidden characters", restorable("mine.xml", own("mine").replaceFirst("name=\"", "name=\"&#x202E;")))
        assertFalse("a family the list has no section for", restorable("my-stroke.xml", boards.getValue("stroke").replaceFirst("id=\"stroke\"", "id=\"my-stroke\" based-on=\"qwerty\"")))
        assertTrue("a 注音 board of one's own", restorable("my-zhuyin.xml", boards.getValue("zhuyin").replaceFirst("id=\"zhuyin\"", "id=\"my-zhuyin\" based-on=\"zhuyin\"")))
        assertFalse("an app's board's id", restorable("k18.xml", boards.getValue("k18").replaceFirst("id=\"k18\"", "id=\"k18\" based-on=\"k18\"")))
        assertFalse("a key name's prefix", restorable("g18.xml", own("g18")))
        assertTrue("a board lacking what its base has, taken as at import", restorable("mine.xml", own("mine").replace("role=\"backspace\" ", "")))
        assertFalse("for a newer app", restorable("mine.xml", own("mine").replaceFirst("<defaults", "<meta min-app=\"9.0.0\"/>\n  <defaults")))
        // a number board whose pad lacks a digit: told at import, taken there and here alike
        val numbers = boards.getValue("number").replaceFirst("id=\"number\"", "id=\"my-num\" based-on=\"number\" pads=\"phone\"")
        assertTrue("a number board", restorable("my-num.xml", numbers))
        assertTrue("its phone pad without 5", restorable("my-num.xml", numbers.replace("send=\"sym:KP_5\"", "send=\"commit:x\"")))
    }
}
