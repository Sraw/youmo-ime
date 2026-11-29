/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.engine.Drawn
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.Part
import org.fcitx.fcitx5.android.scene.engine.PlacedText
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.engine.markAt
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A command's slot drawn as its short name: as a set text is, its own icon where the name has no room. */
class CommandTextMarksTest {

    private fun named(text: String, icon: String) = MarkContent.Text(text, sign = MarkContent.Icon(icon))

    private fun key(form: String, key: String, mark: MarkContent, at: KeyMarks.At = KeyMarks.At.TopLeft, density: Double? = null): KeyNode {
        val f = Forms.all.getValue(form)
        val env = Forms.env("qwerty", if (density == null) f else f.copy(density = density))
        val marks = MarkSettings(upAt = at.yielded, downAt = at, shortcuts = Fixtures.presetMarks + ("$key:down" to mark), user = setOf("$key:down"))
        return Forms.scene("qwerty", env.copy(marks = marks)).keys.first { it.shortcut == key }
    }

    private fun drawn(k: KeyNode) = k.ops(false).mapNotNull { (it as? Op.Text)?.text ?: (it as? Op.Icon)?.name }

    @Test
    fun theLadderIsTheCommandsIconAlone() {
        assertEquals(listOf<MarkContent>(MarkContent.Icon("content-copy")), named("复制", "content-copy").ladder)
        assertEquals(listOf(MarkContent.Text("现…"), MarkContent.Text.SIGN), MarkContent.Text("现在…", "现…").ladder)
    }

    @Uat("KB-119")
    @Test
    fun aCommandsNameIsDrawnWhereItsIconWas() {
        val c = key("block", "full/c", named("复制", "content-copy"))
        assertTrue("复制" in drawn(c), "c draws ${drawn(c)}")
        assertTrue("content-copy" !in drawn(c))
        assertEquals(mapOf(false to MarkFate.AsSet), c.fates)
        val icon = key("block", "full/c", MarkContent.Icon("content-copy"))
        assertTrue("content-copy" in drawn(icon))
    }

    @Uat("KB-120")
    @Test
    fun aNameWithNoRoomIsTheCommandsIcon() {
        val j = key("compact", "full/j", named("现在怎么样", "content-paste"), KeyMarks.At.Bottom, NARROW)
        assertTrue("content-paste" in drawn(j), "j draws ${drawn(j)}")
        assertTrue(drawn(j).none { it.startsWith("现") }, "j draws ${drawn(j)}")
        assertEquals(mapOf(false to MarkFate.Sign), j.fates)
    }

    // FakeMeasurer's 0.6 em advance: 「Paste」 is squeezed to 0.68 of itself on a phone's key, past 0.65 one-handed
    @Uat("KB-120")
    @Test
    fun aNameSqueezedPastReadingIsTheCommandsIcon() {
        val block = key("block", "full/c", named("Paste", "content-paste"))
        assertTrue("Paste" in drawn(block), "c draws ${drawn(block)}")
        val narrow = key("one-handed-left", "full/c", named("Paste", "content-paste"))
        assertTrue("content-paste" in drawn(narrow) && "Paste" !in drawn(narrow), "c draws ${drawn(narrow)}")
        assertEquals(mapOf(false to MarkFate.Sign), narrow.fates)
        val own = key("one-handed-left", "full/c", MarkContent.Text("Paste"))
        assertTrue("Paste" in drawn(own), "a text of the user's own is squeezed as before: ${drawn(own)}")
    }

    // the label's ladder as a set text's, its last rung the command's icon, not the short-text sign; squeezed
    // a user's alias, a command's or a text's, reads as a name: whole, squeezed only so far, then cut, then the sign
    @Uat("KB-141")
    @Test
    fun aUsersAliasIsDrawnAsANameThenCutThenItsSign() {
        for (sign in listOf(MarkContent.Icon("content-paste"), MarkContent.Text.SIGN)) {
            val fits = MarkContent.Text("输入法", "输入…", sign, named = true)
            assertTrue("输入法" in drawn(key("block", "full/j", fits, KeyMarks.At.Bottom)), "block: ${drawn(key("block", "full/j", fits, KeyMarks.At.Bottom))}")
            val long = MarkContent.Text("现在几点了呢", "现在…", sign, named = true)
            fun at(form: String) = key(form, "full/j", long, KeyMarks.At.Bottom, NARROW)
            assertEquals(mapOf(false to MarkFate.Shortened("现在…")), key("block", "full/j", long, KeyMarks.At.Bottom).fates)
            for (form in listOf("split", "compact")) {
                assertTrue(sign.name in drawn(at(form)), "$form: ${drawn(at(form))}")
                assertEquals(mapOf(false to MarkFate.Sign), at(form).fates, form)
            }
        }
    }

    // its place settled on the loose cell, its squeeze on the snapped one: never past the place's right
    @Test
    fun aNameWiderThanItsPlaceIsSqueezedIntoIt() {
        val name = Drawn(listOf(PlacedText("Paste", 10.0, 20.0, 10.0, 0.7, "sans", 400, Part.Shortcut)), emptyList(), Box(11.0, 10.0, 51.0, 21.0))
        val out = name.markAt(Box(100.0, 10.0, 139.0, 21.0), 1.0, null)
        assertEquals(0.7 * 39.0 / 40.0, out.texts[0].scaleX, 1e-9)
        assertEquals(100.0 - 39.0 / 40.0, out.texts[0].x, 1e-9)
        assertEquals(0.7, name.markAt(Box(100.0, 10.0, 140.0, 21.0), 1.0, null).texts[0].scaleX, "as wide as its place: as it was")
    }

    private companion object {
        // SwipeTextsDrawnTest's: a 360 dp phone
        const val NARROW = 3.0
    }
}
