/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.voice

import org.fcitx.fcitx5.android.input.voice.VoiceWriting.Rule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertThrows
import org.junit.Assert.assertTrue
import org.junit.Test
import org.junit.rules.TemporaryFolder
import java.io.File

class VoiceWritingManagerTest {

    @get:org.junit.Rule
    val folder = TemporaryFolder()

    @Test
    fun noFileIsNoRule() {
        val read = VoiceWritingManager.load(File(folder.root, "voice/writing.txt"))
        assertTrue(read.rules.isEmpty() && read.unread.isEmpty() && !read.newer)
    }

    @Test
    fun whatIsWrittenLoadsBackWithTheLinesThatDidNotRead() {
        val file = File(folder.root, "voice/writing.txt")
        VoiceWritingManager.write(listOf(Rule("微信", "WeChat"), Rule("克", "g", afterNumber = true)), listOf("微 信\tx"), file)
        assertEquals("# youmo-voice-writing 1\n微信\tWeChat\n克\tg\t数字后\n微 信\tx\n", file.readText())
        val read = VoiceWritingManager.load(file)
        assertEquals(listOf(Rule("微信", "WeChat"), Rule("克", "g", afterNumber = true)), read.rules)
        assertEquals(listOf("微 信\tx"), read.unread)
        assertEquals(listOf("writing.txt"), file.parentFile!!.list()!!.toList())
    }

    // a later version's file: this build reads none of it and would write it all away
    @Test
    fun aLaterVersionsFileIsNotWrittenOver() {
        val file = File(folder.root, "writing.txt")
        val later = "# youmo-voice-writing 2\n微信\tWeChat\t{\"new\": 1}\n"
        file.writeText(later)
        assertTrue(VoiceWritingManager.load(file).newer)
        assertThrows(VoiceWritingManager.Newer::class.java) { VoiceWritingManager.write(listOf(Rule("微信", "WeChat")), to = file) }
        assertEquals(later, file.readText())
    }
}
