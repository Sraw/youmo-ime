/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

import org.fcitx.fcitx5.android.engine.rs.SceneFiles
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.engine.rs.TestScenes
import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// what a scene key does, all of it its layout's
class SceneBehaviorTest {

    private val theme = SceneData.theme("material-light.xml")

    private fun keys(name: String, input: Input = SceneData.portrait.input): Map<String, KeyNode> {
        val env = SceneData.portrait.copy(input = input)
        return TestScenes.scene(theme, SceneData.read("$name.xml"), env, fragments = mapOf("grouped-bottom" to SceneData.read("grouped-bottom.xml"))).keys.associateBy { it.id }
    }

    @Test
    fun aLayoutsWordsReadAsWhatTheyDo() {
        val words = mapOf(
            "," to SceneAction.Key(","),
            "😀" to SceneAction.Key("😀"),
            "sym:BackSpace" to SceneAction.Sym("BackSpace"),
            "layout:Symbol" to SceneAction.Layout("Symbol"),
            "picker:" to SceneAction.Picker(null),
            "picker:Emoji" to SceneAction.Picker("Emoji"),
            "commit:.com" to SceneAction.Commit(".com"),
            "code:U+FF0C" to SceneAction.Code(0xFF0C),
            "keypad:7" to SceneAction.Keypad(7),
            "caps" to SceneAction.Caps(false),
            "caps:lock" to SceneAction.Caps(true),
            "shortcut:copy" to SceneAction.Shortcut("copy"),
            "emoji-search:on" to SceneAction.EmojiSearch("on"),
            "lang" to SceneAction.Command("lang"),
            "action:zhuyin" to SceneAction.Placeholder("zhuyin"),
        )
        words.forEach { (raw, action) -> assertEquals(raw, action, SceneAction.of(raw)) }
        val nones = listOf(
            "code:FF0C", "code:U+XYZ", "code:U+110000", "code:U+D800", "code:U+DFFF", "keypad:12", "keypad:x", "caps:once",
            "launch:rockets", "layout:", "emoji-search:maybe", "emoji-search:",
        )
        val logged = mutableListOf<String>()
        val sink = CoreLog.errorSink
        CoreLog.errorSink = { logged += it }
        try {
            for (none in nones) {
                assertNull(none, SceneAction.of(none))
                assertTrue(none, logged.removeLast().contains("\"$none\""))
                // the reader takes none of them either: the two agree
                assertNull(none, asRead(none))
            }
        } finally {
            CoreLog.errorSink = sink
        }
        assertEquals(SceneAction.Code(0x10FFFF), SceneAction.of("code:U+10FFFF"))
    }

    // every form the reader takes is an action the app reads: none it lets through reads as nothing
    @Test
    fun everyWordTheReaderTakesIsAnAction() {
        val forms = listOf(
            "q", ":", "😀", "sym:BackSpace", "sym:", "picker:", "picker:Emoji", "shortcut:copy", "shortcut:",
            "layout:Symbol", "layout:a", "emoji-search:on", "emoji-search:off", "action:zhuyin", "action:zhuyin-slot", "action:tone-1",
            "action:tone-5", "commit:.com", "commit::", "code:U+0000", "code:U+FF0C", "code:U+F0104", "code:U+10FFFF", "keypad:0",
            "keypad:9", "caps", "caps:lock", "lang", "ime-picker", "quickphrase", "unicode", "panel-back", "panel-lock",
            "space-long-press", "begin-selection-swipe", "delete-selection", "move-selection", "lookup",
        )
        for (form in forms) {
            assertEquals(form, form, asRead(form))
            assertTrue(form, SceneAction.of(form) != null)
        }
    }

    // the action a layout's file is read to have, null where it is refused
    private fun asRead(action: String): String? {
        val text = "<keyboard xmlns=\"${TestScenes.LAYOUT_NAMESPACE}\" id=\"t\" name=\"t\" family=\"grouped\" columns=\"10\"><row><key id=\"a\" label=\"a\" send=\"$action\"/></row></keyboard>"
        val read = SceneFiles.layoutRead(text).orNull() as? Parsed.Ok ?: return null
        return ((read.value.parts.single() as Row).cells.single() as Key).attrs.actions["send"]
    }

    private fun node(key: String): KeyNode {
        val text = "<keyboard xmlns=\"${TestScenes.LAYOUT_NAMESPACE}\" id=\"t\" name=\"t\" family=\"grouped\" columns=\"10\"><defaults kind=\"letter\"/><row>$key</row></keyboard>"
        return TestScenes.scene(theme, text, SceneData.portrait).keys.single()
    }

    @Test
    fun aGroupInAnIncludedFragmentIsWhereItIsIncluded() {
        val ns = TestScenes.LAYOUT_NAMESPACE
        val top = TestScenes.layout("<keyboard xmlns=\"$ns\" id=\"t\" name=\"t\" family=\"grouped\" columns=\"10\"><row><key id=\"a\" label=\"A\" letters=\"a\"/></row><include src=\"f\"/><row><key id=\"c\" label=\"C\" letters=\"c\"/></row></keyboard>")
        val f = TestScenes.fragment("<fragment xmlns=\"$ns\" id=\"f\"><row><key id=\"b\" label=\"B\" letters=\"b\" shortcut=\"x/b\"/></row></fragment>")
        assertEquals(listOf("a", "b", "c"), SceneGroups.of(top, mapOf("f" to f)))
        // the fragment's shortcut names too (SceneMarks)
        assertTrue("x/b" in SceneMarks.names(top, listOf(f)))
        assertTrue("x/b" !in SceneMarks.names(top))
    }
}
