/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.graphics.Bitmap
import android.graphics.Canvas
import android.view.View
import android.widget.TextView
import androidx.core.view.children
import androidx.core.view.isVisible
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeAssets
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.host.StatusEntry
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.status.StatusAreaGrid
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.After
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Before
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.File

/**
 * ⋯'s panel in each shape of screen, and what the built-in themes draw as chosen (the first candidate, a popup's cell, a
 * button that is on, the panels' category): a few goldens, the whole set for the eye with `-PthemeShots=<dir>`.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "zh-rCN-w393dp-h851dp-port-440dpi")
class LooksScreenshotTest {

    @get:Rule
    val prefs = PrefsRule()

    private val shots: File? = System.getProperty("themeShots.dir")?.takeIf { it.isNotEmpty() }?.let(::File)

    private val realRunner = ThemeAssets.runner
    private val realPoster = ThemeAssets.poster

    @Before
    fun setUp() {
        ThemeAssets.clear()
        ThemeAssets.runner = { it.run() }
        ThemeAssets.poster = { it.run() }
        prefs.set(AppPrefs.getInstance().clipboard.clipboardSuggestion, false)
        prefs.set(ThemeManager.prefs.followSystemDayNightTheme, false)
    }

    @After
    fun tearDown() {
        ThemeAssets.runner = realRunner
        ThemeAssets.poster = realPoster
        ThemeAssets.clear()
        RuntimeEnvironment.setFontScale(1f)
    }

    private fun KeyboardHarness.shoot(name: String, golden: Boolean, view: View = keyboard) {
        // a picture not made ahead comes in after the first draw
        view.draw(Canvas(Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)))
        idle()
        if (golden) capture("LooksScreenshotTest/$name", view)
        val dir = shots ?: return
        relayout()
        val b = Bitmap.createBitmap(view.width, view.height, Bitmap.Config.ARGB_8888)
        view.draw(Canvas(b))
        dir.mkdirs()
        File(dir, "$name.png").outputStream().use { b.compress(Bitmap.CompressFormat.PNG, 100, it) }
    }

    // the engine's toggles as it tells them; [on]: 繁体, 全角 and 英文标点
    private fun KeyboardHarness.toggles(on: Boolean) {
        fun of(id: Int, name: String, icon: String, active: Boolean) = StatusEntry(id, name, "fcitx-$icon-${if (active) "active" else "inactive"}", "", active)
        val entries = listOf(of(1, "chttrans", "chttrans", on), of(2, "punctuation", "punc", !on), of(3, "fullwidth", "fullwidth", on))
        api.statusAreaCached = entries
        emit(HostEvent.StatusArea(entries, KeyboardHarness.PINYIN))
        relayout()
    }

    // every button's circle and whole name on the panel, nothing to scroll to
    private fun KeyboardHarness.assertAllFit(name: String) {
        val list = KeyboardHarness.all(inputView).filterIsInstance<RecyclerView>().first { it.layoutManager is StatusAreaGrid }
        assertFalse(name, list.canScrollVertically(1))
        assertEquals(name, list.adapter!!.itemCount, list.childCount)
        for (cell in list.children) {
            assertTrue(name, cell.bottom <= list.height)
            for (v in KeyboardHarness.all(cell).filter { it is TextView && it.isVisible }) assertTrue("$name ${(v as TextView).text}", v.height > 0 && v.bottom <= cell.height && v.width <= cell.width)
        }
    }

    private fun panel(name: String, theme: Theme, on: Boolean = false, golden: Boolean = true, fits: Boolean = true) {
        if (!golden && shots == null) return
        KeyboardHarness(theme).use { h ->
            h.start()
            h.toggles(on)
            val open = h.service.getString(R.string.expand_toolbar)
            if (KeyboardHarness.all(h.inputView).any { h.shown(it) && it.contentDescription == open }) h.tap(h.described(open))
            h.tap(h.described(h.service.getString(R.string.status_area)))
            h.after(500)
            h.relayout()
            if (fits) h.assertAllFit(name)
            h.shoot("panel_$name", golden)
        }
    }

    private val light get() = ThemeManager.BuiltinThemes.first { !it.isDark }
    private val dark get() = ThemeManager.BuiltinThemes.first { it.isDark }

    @Test
    fun thePanelUpright() {
        panel("light", light)
        panel("dark", dark)
        panel("light_on", light, on = true)
        panel("dark_on", dark, on = true, golden = false)
        prefs.set(AppPrefs.getInstance().internal.useHabits, false)
        panel("light_longest", light, golden = false)
        prefs.set(AppPrefs.getInstance().internal.useHabits, true)
        prefs.set(AppPrefs.getInstance().keyboard.keyboardHeightPercent, 20)
        panel("light_compact", light, golden = false, fits = false)
    }

    @Test
    fun thePanelInLargeText() {
        RuntimeEnvironment.setFontScale(1.5f)
        // a fourth row at this size is scrolled to
        panel("light_large_text", light, fits = false)
    }

    @Test
    @Config(qualifiers = "zh-rCN-w851dp-h393dp-land-440dpi")
    fun thePanelTurned() {
        panel("land", light)
        panel("land_dark", dark, golden = false)
    }

    @Test
    @Config(qualifiers = "zh-rCN-w800dp-h1280dp-port-xhdpi")
    fun thePanelOnATablet() = panel("tablet", light)

    @Test
    @Config(qualifiers = "zh-rCN-w1280dp-h800dp-land-xhdpi")
    fun thePanelOnATabletTurned() = panel("tablet_land", light, golden = false)

    @Test
    @Config(qualifiers = "en-rUS-w393dp-h851dp-port-440dpi")
    fun thePanelInEnglish() = panel("english", light, golden = false)

    private val goldens = setOf("jianlan_dark", "suya_dark", "chengfeng_light", "qingxin_light", "cream_light")

    private val ids = mapOf(
        "简蓝" to "jianlan", "橙风" to "chengfeng", "素雅" to "suya", "清心" to "qingxin", "墨灰" to "mohui", "液态玻璃" to "liquid_glass",
        "霓虹赛博" to "neon_cyber", "国风·天青" to "tianqing", "机械键帽" to "keycap", "奶油" to "cream", "护眼·纸色" to "paper", "多巴胺" to "dopamine",
    )

    private fun themes(): List<Pair<String, Theme>> {
        val all = ThemeManager.BuiltinPackThemes.map { ids.getValue(it.file) to it } + ThemeManager.BuiltinThemes.map { it.name.substringBefore('#') to it }
        return all.map { (id, t) -> "${id}_${if (t.isDark) "dark" else "light"}" to t }
    }

    @Test
    fun whatIsChosenInEachBuiltInTheme() {
        prefs.set(AppPrefs.getInstance().internal.toolbarButtons, "trad_simp,full_width,punctuation,undo,-globe,|,emoji,hide")
        for ((name, theme) in themes()) {
            val golden = name in goldens
            if (!golden && shots == null) continue
            KeyboardHarness(theme).use { h ->
                h.start()
                h.toggles(on = true)
                h.tap(h.described(h.service.getString(R.string.expand_toolbar)))
                h.shoot("bar_$name", golden, h.bar)
                h.api.candidates = listOf("你", "尼", "呢", "泥", "拟", "逆").mapIndexed { i, w -> CandidateWord("${i + 1}.", w, listOf("wq", "nx", "kn")[i % 3]) }.toTypedArray()
                h.emit(HostEvent.Candidates(6, h.api.candidates.toList()))
                h.after(300)
                val g = h.key("g")
                val finger = h.finger(g, h.at(g))
                h.after(700)
                h.shoot("held_$name", golden, h.inputView)
                finger.up(h.at(g))
                h.api.candidates = emptyArray()
                h.emit(HostEvent.Candidates(0, emptyList()))
                h.after(300)
                h.tap(h.described(h.service.getString(R.string.a11y_key_emoji)))
                h.after(500)
                h.shoot("tab_$name", golden = false)
            }
        }
    }
}
