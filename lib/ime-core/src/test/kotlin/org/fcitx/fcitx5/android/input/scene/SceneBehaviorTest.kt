/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.scene

import org.fcitx.fcitx5.android.core.CoreLog
import org.fcitx.fcitx5.android.scene.KeyNode
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.SceneBuilder
import org.fcitx.fcitx5.android.scene.layout.Fragment
import org.fcitx.fcitx5.android.scene.layout.Layout
import org.fcitx.fcitx5.android.scene.layout.LayoutReader
import org.junit.Assert.assertEquals
import org.junit.Assert.assertNull
import org.junit.Assert.assertTrue
import org.junit.Test

// what a scene key does, all of it its layout's
class SceneBehaviorTest {

    private val theme = SceneData.theme("material-light.xml")

    private fun layout(name: String): Layout = (LayoutReader.layout(SceneData.read("$name.xml")) as Parsed.Ok).value

    private val bottom: Fragment = (LayoutReader.fragment(SceneData.read("grouped-bottom.xml")) as Parsed.Ok).value

    private fun keys(name: String, input: Input = SceneData.portrait.input): Map<String, KeyNode> {
        val env = SceneData.portrait.copy(input = input)
        val built = SceneBuilder(theme, env, SceneData.measurer).build(layout(name), mapOf("grouped-bottom" to bottom))
        return (built as Parsed.Ok).value.keys.associateBy { it.id }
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
                assertNull(none, LayoutReader.action(none))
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
            assertEquals(form, form, LayoutReader.action(form))
            assertTrue(form, SceneAction.of(form) != null)
        }
    }

    private fun node(key: String): KeyNode {
        val text = "<keyboard xmlns=\"${LayoutReader.NAMESPACE}\" id=\"t\" name=\"t\" family=\"grouped\" columns=\"10\"><defaults kind=\"letter\"/><row>$key</row></keyboard>"
        val l = (LayoutReader.layout(text) as Parsed.Ok).value
        return (SceneBuilder(theme, SceneData.portrait, SceneData.measurer).build(l, emptyMap()) as Parsed.Ok).value.keys.single()
    }

    @Test
    fun aGroupInAnIncludedFragmentIsWhereItIsIncluded() {
        val ns = LayoutReader.NAMESPACE
        val top = (LayoutReader.layout("<keyboard xmlns=\"$ns\" id=\"t\" name=\"t\" family=\"grouped\" columns=\"10\"><row><key id=\"a\" label=\"A\" letters=\"a\"/></row><include src=\"f\"/><row><key id=\"c\" label=\"C\" letters=\"c\"/></row></keyboard>") as Parsed.Ok).value
        val f = (LayoutReader.fragment("<fragment xmlns=\"$ns\" id=\"f\"><row><key id=\"b\" label=\"B\" letters=\"b\" shortcut=\"x/b\"/></row></fragment>") as Parsed.Ok).value
        assertEquals(listOf("a", "b", "c"), SceneGroups.of(top, mapOf("f" to f)))
        // the fragment's shortcut names too (SceneMarks)
        assertTrue("x/b" in SceneMarks.names(top, listOf(f)))
        assertTrue("x/b" !in SceneMarks.names(top))
    }
}
