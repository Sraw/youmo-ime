/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.engine.rs.TestScenes
import org.fcitx.fcitx5.android.scene.engine.Env
import org.fcitx.fcitx5.android.scene.engine.FixedMeasurer
import org.fcitx.fcitx5.android.scene.engine.Input
import org.fcitx.fcitx5.android.scene.engine.KeyStyleOver
import org.fcitx.fcitx5.android.scene.engine.MarkContent
import org.fcitx.fcitx5.android.scene.engine.MarkSettings
import org.fcitx.fcitx5.android.scene.engine.Shift
import org.fcitx.fcitx5.android.scene.engine.Texts
import org.fcitx.fcitx5.android.scene.keys.ScrollItem
import org.fcitx.fcitx5.android.scene.layout.Include
import org.fcitx.fcitx5.android.scene.layout.Key
import org.fcitx.fcitx5.android.scene.layout.Row
import org.fcitx.fcitx5.android.scene.layout.Text
import org.fcitx.fcitx5.android.scene.look.Keys
import org.fcitx.fcitx5.android.scene.look.LookDefaults
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.Palette
import org.fcitx.fcitx5.android.scene.rules.KeyMarks
import org.fcitx.fcitx5.android.scene.rules.SplitKeyboard
import java.io.File
import kotlin.test.Test
import kotlin.test.assertContentEquals
import kotlin.test.assertEquals
import kotlin.test.assertFalse
import kotlin.test.assertNotEquals
import kotlin.test.assertNull
import kotlin.test.assertTrue

/** Layouts and scenes as Rust hands them over, and what the app asks of them and of the environment it draws them in. */
class SceneReadTest {
    private fun text(id: String) = File(System.getProperty("scene.layouts"), "$id.xml").readText()

    private val portrait = Env(1080.0, 720.0, 2.625, texts = Texts(imeName = "拼音", returnLabel = "发送", alts = mapOf("full/q" to "1")))

    private fun scene(id: String, env: Env = portrait) =
        TestScenes.scene(ThemeText.materialLight, text(id), env, fragments = mapOf("grouped-bottom" to text("grouped-bottom")))

    @Test
    fun aLayoutsKeysAreAsWritten() {
        val k14 = TestScenes.layout(text("k14"))
        assertEquals(listOf("k14", "grouped"), listOf(k14.id, k14.family))
        assertEquals("grouped-bottom", k14.parts.filterIsInstance<Include>().single().src)
        val keys = k14.parts.filterIsInstance<Row>().flatMap { it.cells }.filterIsInstance<Key>()
        val qw = keys.first { it.letters?.group == "qw" }
        assertTrue(qw.leans)
        assertEquals("qw", qw.letters.toString())
        assertEquals("{group:qw}", qw.attrs.label.toString())
        assertFalse(keys.first { it.letters == null || it.letters.group.length < 2 }.leans)
        // what a key says is over its row's and its board's
        val under = k14.defaults
        assertEquals(qw.attrs.label, qw.attrs.over(under).label)
        assertEquals(under.kind, qw.attrs.copy(kind = null).over(under).kind)
        assertEquals("commit:.com", TestScenes.layout(text("qwerty").replaceFirst("label=\"{case:q}\"", "label=\"q\" swipe-up=\"commit:.com\"")).parts
            .filterIsInstance<Row>().first().cells.filterIsInstance<Key>().first().attrs.actions["swipe-up"])
        assertEquals("{space}", Text.Binding("space", null).toString())
    }

    @Test
    fun aTouchIsOfTheKeyItHits() {
        val s = scene("qwerty")
        val q = s.keys.first { it.id == "q" }
        assertEquals("q", q.label)
        assertEquals("1", q.alt)
        assertEquals("q", s.keyAt(q.bounds.centerX, q.bounds.centerY)?.id)
        // a pixel out is just inside
        assertEquals(s.keyAt(0.0, q.bounds.centerY), s.keyAt(-3.0, q.bounds.centerY))
        assertEquals(s.keyAt(s.width - 1, s.height - 1), s.keyAt(s.width + 3, s.height + 3))
        assertNotEquals(q.ops(false), q.ops(true))
        assertFalse(s.backspaceOnTop)
        assertTrue(scene("nine").backspaceOnTop)
        assertEquals("发送", s.keys.first { it.role == "enter" }.a11y)
    }

    @Test
    fun whatTheKeyboardIsInChangesWhatIsDrawn() {
        val plain = scene("qwerty").keys.first { it.id == "q" }
        fun q(env: Env) = scene("qwerty", env).keys.first { it.id == "q" }
        assertEquals("Q", q(portrait.copy(texts = portrait.texts.copy(keepUppercase = true))).label)
        assertTrue(KeyState.Locked in scene("qwerty", portrait.copy(shift = Shift.Lock)).keys.first { it.role == "shift" }.states)
        val round = q(portrait.copy(keyStyle = KeyStyleOver(null, null, 9.0)))
        assertNotEquals(plain.ops(false).filterIsInstance<Op.Fill>(), round.ops(false).filterIsInstance<Op.Fill>())
        val marked = q(portrait.copy(marks = MarkSettings(upAt = KeyMarks.At.BottomLeft, shortcuts = mapOf("full/q:down" to MarkContent.Icon("undo")))))
        assertEquals("undo", marked.ops(false).filterIsInstance<Op.Icon>().single().name)
        assertEquals("keyboard=qwerty", portrait.copy(board = "qwerty").scenes.single { it.startsWith("keyboard") })
        val list = portrait.copy(scrollItems = mapOf("nine" to listOf(ScrollItem.Text("；"), ScrollItem.Text("、"))))
        assertTrue(scene("nine", list).slots.isNotEmpty())
    }

    @Test
    fun theScenesAThemeIsAskedIn() {
        val all = Env(
            1080.0, 720.0, 2.625, landscape = true, compact = true, dark = true, flat = true, split = true,
            input = Input(ime = "table", table = "wbx", field = "url"), board = "qwerty", base = "k18",
        )
        assertEquals(setOf("landscape", "compact", "dark", "flat", "split", "im=table", "im=wbx", "field=url", "keyboard=qwerty", "keyboard=k18"), all.scenes)
        assertEquals(setOf("im=pinyin"), portrait.copy(input = Input(field = "text")).scenes)
        assertEquals(setOf("im=x"), portrait.copy(typed = setOf("im=x")).scenes)
        assertEquals(411, portrait.widthDp)
        assertTrue("one-handed" in portrait.copy(width = 1800.0, density = 1.5, oneHanded = SplitKeyboard.Dock.LEFT).scenes)
        assertTrue("floating" in portrait.copy(floating = 0.8, oneHanded = SplitKeyboard.Dock.LEFT).scenes)
        assertTrue(KeyStyleOver(null, null, null).none)
        assertFalse(KeyStyleOver(null, null, 0.0).none)
        val marks = MarkSettings(shortcuts = mapOf("full/q:up" to MarkContent.Symbol("1")))
        assertTrue(marks.of("full/q", up = true).symbol)
        assertEquals(listOf<MarkContent>(MarkContent.Empty, MarkContent.Empty), listOf(marks.of("full/q", up = false), marks.of(null, up = true)))
    }

    @Test
    fun aSpaceBetweenLettersIsHalfEachSide() {
        val plain = FixedMeasurer.measure("ab", "system", 400, 10.0)
        assertEquals(plain, FixedMeasurer.measure("ab", "system", 400, 10.0, 0.0))
        val spaced = FixedMeasurer.measure("ab", "system", 400, 10.0, 0.1)
        assertEquals(plain.advance + 2, spaced.advance)
        assertEquals(listOf(plain.ink.left + 0.5, plain.ink.right + 1.5), listOf(spaced.ink.left, spaced.ink.right))
    }

    @Test
    fun aFlightIsTheSameOfTheSameSeed() {
        val e = KeyEffect.Particles("star.png", 12, 24.0, 600)
        assertContentEquals(e.ends(5), e.ends(5))
        assertFalse(e.ends(5).contentEquals(e.ends(6)))
        for ((x, y) in e.ends(5).toList().chunked(2).map { it[0] to it[1] }) assertTrue(kotlin.math.hypot(x, y) in 12.0..24.0)
    }

    @Test
    fun aLooksColoursAreTheRustThemes() {
        val look = LookDefaults.look(Palette(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21))
        val theme = TestScenes.theme(TestScenes.themeXml(look, "a", false))
        assertEquals(LookTheme.colors(look.palette).toMap(), theme.colors.mapValues { it.value.value })
        assertNull(LookTheme.candidateFont(look.text))
        assertEquals("system" to 700, LookTheme.candidateFont(look.text.copy(candidateWeight = 700)))
        assertEquals("candidate" to 700, LookTheme.candidateFont(look.text.copy(candidateFont = "a.ttf", candidateWeight = 700)))
        assertEquals(100 + 10 * Keys.MAX_OVERRIDES, LookTheme.MAX_STYLES)
        assertEquals(listOf("theme", "mine"), listOf("  ", "mine").map(LookTheme::themeName))
        assertEquals("x".repeat(63), LookTheme.themeName("x".repeat(63) + "\uD83D\uDE00"), "no half of a pair")
    }
}
