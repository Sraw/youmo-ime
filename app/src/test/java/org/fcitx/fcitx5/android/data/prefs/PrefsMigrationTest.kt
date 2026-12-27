/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.prefs

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.uat.withoutLibrary
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.w3c.dom.Element
import java.io.File
import java.util.zip.ZipFile
import javax.xml.parsers.DocumentBuilderFactory

/**
 * Every setting this version's first start changes in what an older version left: each released backup's preferences,
 * and settings those versions stored, against `src/test/resources/migration/golden.txt`.
 * contract: the users' settings through an upgrade. `PREFS_GOLDEN_RECORD=1` records it.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class PrefsMigrationTest {

    private val sp = RuntimeEnvironment.getApplication().getSharedPreferences("prefs-migration-test", Context.MODE_PRIVATE)

    private val golden = File("src/test/resources/migration/golden.txt")

    private val bar = "undo,redo,cursor_move,clipboard,|,emoji,voice,hide"

    private val setByHand: Map<String, Map<String, Any>> = mapOf(
        "a new install" to emptyMap(),
        "0.3" to mapOf(
            "pid" to 1, "swipe_symbol_behavior" to "Up", "expand_keypress_area" to true, "vivo_keypress_workaround" to true, "popup_overrides" to "q ! 1 Q",
        ),
        "0.4" to mapOf(
            "pid" to 1, "swipe_symbol_behavior" to "Disabled", "english_on_nine_keys" to true, "glide_typing" to true, "punctuation_position" to "Bottom",
            "popup_overrides" to "q ! 1 Q\n, 。 ？", "t9_symbols" to "1 . ,", "t9_letters" to "Lower",
        ),
        "0.5.0" to mapOf(
            "pid" to 1, "swipe_layers" to "SymbolDownOnly", "key_shortcuts" to "full/q\ttext:你好\nfn/space.up\tnone",
            "punctuation_position" to "BottomRight", "shortcut_mark_position" to "TopLeft", "stroke_filter" to true, "glide_typing" to false,
            "popup_overrides" to "q ! 1 Q\nw", "t9_symbols" to "1 . ,",
        ),
        "0.5.2, both marks in one place" to mapOf(
            "pid" to 1, "swipe_layers" to "Off", "punctuation_position" to "TopLeft", "shortcut_mark_position" to "TopLeft", "toolbar_buttons" to bar,
        ),
        "0.5's of other types" to mapOf(
            "pid" to 1, "swipe_symbol_behavior" to 1, "key_shortcuts" to 2, "punctuation_position" to true, "glide_typing" to "x",
            "popup_overrides" to 1, "t9_symbols" to false, "key_lists" to 3,
        ),
        "a beta of 0.6" to mapOf(
            "pid" to 1, "key_lists" to "@1\nfull/w\toff", "key_popups" to "q\t1", "popup_overrides" to "w 2", "key_swipes" to "@1\tfirst-up",
            "canvas_keyboard" to true, "voice_polish" to false,
        ),
        "0.6.0" to mapOf(
            "pid" to 1, "key_drawing" to "Handwriting", "toolbar_buttons" to "undo,|,voice,hide", "key_lists" to "@2\nfull/w\toff\nt9/2\toff",
            "key_swipes" to "@1\tfirst-down\nfull/q.up\ttext:你好", "swipe_up_position" to "TopLeft", "swipe_down_position" to "TopLeft",
            "last_candidate_reading" to "Pinyin", "rust_engine" to true,
        ),
        "0.6.0 with 0.5's merged in" to mapOf(
            "pid" to 1, "key_swipes" to "@1\tfirst-up\nfull/a.up\tnone", "swipe_layers" to "Off", "key_shortcuts" to "full/q\tcopy", "swipe_up" to true,
        ),
        "0.6.1" to mapOf(
            "pid" to 1, "toolbar_buttons" to bar.replace("clipboard,", "clipboard,-handwriting,"), "toolbar_handwriting_looked" to true, "key_drawing" to "Glide",
        ),
        "0.7.0" to mapOf(
            "pid" to 1, "key_lists" to "@2\n#copied\tluan17\nt9/2\toff", "key_swipes" to "@1\tfirst-up\n#copied\tluan17\nfn/zero.up\ttext:w",
            "pinyin_keyboard" to "NineKeys", "rust_engine_off_by_panics" to true,
        ),
        "0.8.0" to mapOf(
            "pid" to 1, "key_lists" to "@2\n#copied\tluan17\n#copied\tstroke\n#copied\tstroke0\nfull/w\toff",
            "key_swipes" to "@1\tfirst-up\n#copied\tluan17\n#copied\tstroke\n#copied\tstroke0\nfull/q.up\tcopy",
            "calculation_replaces_sum" to true, "pinyin_keyboard" to "Keys18", "shuangpin_keyboard" to "Keys14", "toolbar_buttons" to bar, "stroke_page_hint_shown" to true,
        ),
        "a later version" to mapOf(
            "pid" to 1, "key_lists" to "@4\nfull/q\toff", "key_swipes" to "@2\tfirst-down\nfull/a.up\tcopy", "keyboard_layouts_offered" to "@9\nx",
        ),
    )

    private fun released(): Map<String, Map<String, Any>> =
        File("src/test/resources/backups/legacy").listFiles { f -> f.name.endsWith(".zip") }!!.sorted().associate { zip ->
            zip.name.removeSuffix(".zip") to ZipFile(zip).use { z ->
                val entry = z.entries().toList().single { it.name.startsWith("shared_prefs/") && it.name.endsWith("_preferences.xml") }
                val nodes = DocumentBuilderFactory.newInstance().newDocumentBuilder().parse(z.getInputStream(entry)).documentElement.childNodes
                (0 until nodes.length).map(nodes::item).filterIsInstance<Element>().associate { it.getAttribute("name") to valueOf(it) }
            }
        }

    private fun valueOf(e: Element): Any = when (e.tagName) {
        "string" -> e.textContent
        "int" -> e.getAttribute("value").toInt()
        "long" -> e.getAttribute("value").toLong()
        "float" -> e.getAttribute("value").toFloat()
        "boolean" -> e.getAttribute("value").toBoolean()
        else -> error("no setting is a ${e.tagName}")
    }

    private fun SharedPreferences.Editor.put(key: String, value: Any) = when (value) {
        is String -> putString(key, value)
        is Int -> putInt(key, value)
        is Long -> putLong(key, value)
        is Float -> putFloat(key, value)
        is Boolean -> putBoolean(key, value)
        else -> error(key)
    }

    private fun started(old: Map<String, Any>, before: () -> Unit = {}): Map<String, *> {
        sp.edit(commit = true) { clear(); old.forEach { (key, value) -> put(key, value) } }
        before()
        AppPrefs(sp).dropRetired()
        return sp.all
    }

    private fun changes(old: Map<String, *>, new: Map<String, *>) = (old.keys + new.keys).sorted().filter { old[it] != new[it] }
        .map { "$it: ${text(old[it])} -> ${text(new[it])}" }

    private fun text(value: Any?) = if (value == null) "none" else "${value.javaClass.simpleName} \"${value.toString().replace("\n", "\\n").replace("\t", "\\t")}\""

    @Test
    fun everyVersionsSettingsComeOverAsRecorded() {
        val now = buildString {
            for ((name, old) in released() + setByHand) {
                val new = started(old)
                appendLine("== $name")
                changes(old, new).forEach(::appendLine)
                AppPrefs(sp).dropRetired()
                assertEquals("$name: a second start", new, sp.all)
                val later = started(old) { withoutLibrary { AppPrefs(sp).dropRetired() } }
                changes(new, later).forEach { appendLine("after a start without the library: $it") }
            }
        }
        if (System.getenv("PREFS_GOLDEN_RECORD") == "1") golden.apply { parentFile!!.mkdirs() }.writeText(now) else assertEquals(golden.readText(), now)
    }
}
