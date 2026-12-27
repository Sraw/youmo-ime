/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.graphics.drawable.ColorDrawable
import android.text.Spanned
import android.text.style.ForegroundColorSpan
import android.view.View
import android.view.ViewGroup
import android.widget.TextView
import androidx.recyclerview.widget.RecyclerView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.core.CandidateWord
import org.fcitx.fcitx5.android.data.theme.TestThemes
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeAssets
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.LookXml
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.CandidateSpacing
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.candidates.expanded.ExpandedCandidateLayout
import org.fcitx.fcitx5.android.input.candidates.floating.LabeledCandidateItemUi
import org.fcitx.fcitx5.android.input.keyboard.canvas.AndroidTextMeasurer
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneFonts
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemes
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemesRule
import org.fcitx.fcitx5.android.input.keyboard.canvas.drawn
import org.fcitx.fcitx5.android.input.keyboard.canvas.keepPicture
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.look.BarBase
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertNotNull
import org.junit.Assert.assertNull
import org.junit.Assert.assertSame
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import kotlin.math.abs
import kotlin.math.ceil
import kotlin.math.pow
import kotlin.math.roundToInt

/**
 * The candidate bar, the expanded candidates and the hardware keyboard's window as the theme has them; a theme
 * setting none of it (every built-in) the bar of before; the bar's views where the engine's sample bar has them.
 */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class BarThemeTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val themes = SceneThemesRule()

    private val ctx get() = RuntimeEnvironment.getApplication()

    private fun bar(h: KeyboardHarness): RecyclerView = h.inputView.findViewById(R.id.candidate_view)

    private fun items(rv: RecyclerView): List<ViewGroup> = (0 until rv.childCount).map { rv.getChildAt(it) as ViewGroup }

    private fun text(item: ViewGroup): TextView = item.getChildAt(0) as TextView

    private fun runs(t: TextView): List<Pair<String, Int>> {
        val s = t.text as Spanned
        return s.getSpans(0, s.length, ForegroundColorSpan::class.java).map { s.subSequence(s.getSpanStart(it), s.getSpanEnd(it)).toString() to it.foregroundColor }
    }

    private fun KeyboardHarness.candidates(words: List<String>) = shown(words.map { CandidateWord("", it, "") })

    // [total] past the words: the bar stretches what it shows (CandidateSpacing.stretches)
    private fun KeyboardHarness.shown(words: List<CandidateWord>, total: Int = words.size) {
        api.candidates = words.toTypedArray()
        emit(HostEvent.Candidates(total, api.candidates.toList()))
        after(300)
        relayout()
    }

    // only with -Dyoumo.keepBar=true: not written on every run
    private fun keep(v: View, name: String) = keepPicture(java.lang.Boolean.getBoolean("youmo.keepBar"), v, "build/t6a-bar", name)

    @Test
    @Uat("KB-127")
    fun aThemeOfNoneOfItIsTheBarOfBefore() {
        for (block in listOf(false, true)) {
            prefs.set(ThemeManager.prefs.candidateFirstBlock, block)
            for (theme in ThemeManager.BuiltinThemes) {
                assertEquals("${theme.name}, block $block", SceneBar.plain(theme, block), SceneBar.of(ctx, theme))
            }
        }
        prefs.set(ThemeManager.prefs.candidateFirstBlock, false)
        SceneThemes.source = { _, _, _ -> LookXml("not a theme", emptyMap()) }
        val theme = ThemeManager.activeTheme
        assertEquals(SceneBar.plain(theme, block = false), SceneBar.of(ctx, theme))
        val ui = CandidateItemUi(ctx, theme)
        assertTrue(ui.root.background is android.graphics.drawable.StateListDrawable)
        ui.updateCandidate(CandidateWord("", "你", ""), 0)
        assertEquals(listOf("你" to theme.candidateTextColor), runs(text(ui.root as ViewGroup)))
    }

    @Test
    fun theBarIsTheThemes() {
        themes.styled(CAPSULES)
        KeyboardHarness().use { h ->
            h.start()
            h.candidates(WORDS)
            val rv = bar(h)
            val items = items(rv)
            assertEquals(WORDS.size, items.size)
            assertEquals(listOf("1 " to BLUE, "你" to WHITE), runs(text(items[0])))
            assertEquals(listOf("2 " to BLUE, "呢" to INK), runs(text(items[1])))
            assertEquals("呢", text(items[1]).contentDescription.toString())
            val d = h.service.resources.displayMetrics.density
            val top = (6 * d).toInt() + 2
            assertEquals(ACCENT, drawn(items[0]).getPixel(items[0].width / 2, top))
            assertEquals(WHITE, drawn(items[1]).getPixel(items[1].width / 2, top))
            assertEquals("the inset's room: no fill", 0, drawn(items[1]).getPixel(items[1].width / 2, 1))
            val room = items[1].left - items[0].right
            assertEquals((4 * d).toInt() + maxOf(1, (1 * d).toInt()), room)
            val barBitmap = drawn(h.inputView)
            val at = IntArray(2).also(rv::getLocationInWindow)
            val y = at[1] + rv.height / 2
            assertEquals("the bar's base between, no line", BASE, barBitmap.getPixel(at[0] + items[0].right + room / 2, y))
            keep(h.inputView, "capsules")
        }
    }

    @Test
    fun theExpandedCandidatesAreTheThemes() {
        themes.styled(CAPSULES)
        KeyboardHarness().use { h ->
            h.start()
            h.candidates(List(60) { "字$it" })
            h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
            h.after(300)
            h.relayout()
            val layout = h.inputView.findViewById<ViewGroup>(R.id.expanded_candidate_view)
            assertEquals(PANEL, (layout.background as ColorDrawable).color)
            val cells = KeyboardHarness.all(layout).filter { it is TextView && h.shown(it) && (it.text as? Spanned)?.toString()?.contains("字") == true }.toList()
            assertTrue(cells.size > 10)
            for (c in cells.map { it as TextView }) {
                val (label, words) = runs(c)
                assertEquals(BLUE, label.second)
                assertEquals("${words.first.removePrefix("字").toInt() + 1} ", label.first)
                assertEquals(INK, words.second)
            }
            val cell = cells.first().parent as View
            val d = h.service.resources.displayMetrics.density
            assertEquals(WHITE, drawn(cell).getPixel(cell.width / 2, (6 * d).toInt() + 2))
            assertNull((layout as ExpandedCandidateLayout).embeddedKeyboard.background)
            keep(h.inputView, "expanded")
        }
    }

    @Test
    fun thePhysicalKeyboardsWindowIsTheThemes() {
        themes.styled(CAPSULES)
        val theme = ThemeManager.activeTheme
        val ui = LabeledCandidateItemUi(ctx, theme, {})
        ui.root.layoutParams = ViewGroup.LayoutParams(200, 100)
        ui.root.measure(View.MeasureSpec.makeMeasureSpec(200, View.MeasureSpec.EXACTLY), View.MeasureSpec.makeMeasureSpec(100, View.MeasureSpec.EXACTLY))
        ui.update(CandidateWord("1.", "你", ""), active = true, first = true)
        assertEquals(listOf("1." to SELECTED, "你" to SELECTED), runs(ui.root))
        ui.root.layout(0, 0, 200, 100)
        assertEquals(SELECTED_FILL, drawn(ui.root).getPixel(100, 50))
        ui.update(CandidateWord("2.", "呢", ""), active = false, first = false)
        assertEquals(listOf("2." to BLUE, "呢" to INK), runs(ui.root))
        assertEquals(WHITE, drawn(ui.root).getPixel(100, 50))
        themes.styled("<style select=\"candidate\" label-style=\"dot\"/>")
        val dotted = LabeledCandidateItemUi(ctx, theme, {})
        dotted.update(CandidateWord("1.", "你", ""), active = false)
        assertEquals("• 你", dotted.root.text.toString())
        assertEquals("the dot not read out", "你", dotted.root.contentDescription.toString())
        assertNull(ui.root.contentDescription)
    }

    // 首选加底色 on: the first's block on the bar, rounded and inset; none in the expanded table, whose first is on the bar
    @Test
    @Uat("KB-127")
    fun theFirstCandidateHasTheBlock() {
        themes.real()
        ThemeManager.prefs.candidateFirstBlock.setValue(true)
        KeyboardHarness().use { h ->
            h.start()
            h.candidates(WORDS)
            val items = items(bar(h))
            val block = SceneBar.of(h.service, ThemeManager.activeTheme).first.fill!!
            val d = h.service.resources.displayMetrics.density
            val inside = (5 * d).toInt() + 2
            near(block.value, drawn(items[0]).getPixel(items[0].width / 2, inside))
            assertEquals("its inset's room", 0, drawn(items[0]).getPixel(items[0].width / 2, 1))
            assertEquals("the others none", 0, drawn(items[1]).getPixel(items[1].width / 2, inside))
            h.candidates(List(60) { "字$it" })
            h.tap(h.described(h.service.getString(R.string.expand_candidates_list)))
            h.after(300)
            h.relayout()
            val layout = h.inputView.findViewById<ViewGroup>(R.id.expanded_candidate_view)
            val cells = KeyboardHarness.all(layout).filter { it is TextView && h.shown(it) && (it.text as? Spanned)?.toString()?.contains("字") == true }.toList()
            assertTrue(cells.size > 10)
            for (c in cells) {
                val cell = c.parent as View
                assertEquals("${(c as TextView).text}: no block in the table", 0, drawn(cell).getPixel(cell.width / 2, inside))
            }
        }
    }

    // a translucent bar is seen over the keyboard's colour: #40000000 over Pixel's #eeeeee is #b2b2b2, whose accent tint is too
    // near, so the words' at 14% (taken as black, the accent's would be seen and the words' none)
    @Test
    @Uat("KB-127")
    fun aTranslucentBarIsTakenOverTheKeyboard() {
        val light = TestThemes.PixelLight.look
        val palette = light.palette.copy(barColor = 0x40000000, backgroundColor = 0xFFEEEEEE.toInt(), accentKeyBackgroundColor = 0xFF4285F4.toInt(), candidateTextColor = 0xFF212121.toInt())
        val theme = Theme.Custom("translucent", false, light.copy(palette = palette, bar = BarBase.Color))
        assertEquals(Argb(0x24212121), SceneBar.plain(theme, block = true).first.fill)
        // a translucent keyboard over the opaque ground: #105cb5ab over white is near it, the accent seen (taken as #5cb5ab: none)
        val keyboard = light.palette.copy(backgroundColor = 0x105CB5AB, accentKeyBackgroundColor = 0xFF5CB5AB.toInt(), candidateTextColor = 0xFF212121.toInt())
        val over = Theme.Custom("translucent keyboard", false, light.copy(palette = keyboard, bar = BarBase.Transparent))
        assertEquals(Argb(0x475CB5AB), SceneBar.plain(over, block = true).first.fill)
    }

    @Test
    @Uat("KB-129")
    fun theSwitchIsOffTillTurnedOn() {
        themes.real()
        assertFalse("off on a fresh install", ThemeManager.prefs.candidateFirstBlock.getValue())
        val off = SceneBar.of(ctx, ThemeManager.activeTheme)
        assertNull(off.first.fill)
        assertEquals(off.plain, off.first)
        assertEquals("plain without the block: none", null, SceneBar.plain(ThemeManager.activeTheme, block = false).first.fill)
        ThemeManager.prefs.candidateFirstBlock.setValue(true)
        val on = SceneBar.of(ctx, ThemeManager.activeTheme)
        assertNotNull(on.first.fill)
        assertEquals(on.copy(first = off.first), off)
        ThemeManager.prefs.candidateFirstBlock.setValue(false)
        KeyboardHarness().use { h ->
            h.start()
            h.candidates(WORDS)
            val first = items(bar(h))[0]
            assertEquals(0, drawn(first).getPixel(first.width / 2, first.height / 2 - 4))
        }
    }

    // the packs highlight the first by its colour alone (but 简蓝, its own block): the block seen on each one's bar
    @Test
    @Uat("KB-127")
    fun theBuiltInPacksBlocksAreSeenAndTheirWordsRead() {
        ThemeManager.prefs.candidateFirstBlock.setValue(true)
        val packs = ThemeManager.BuiltinPackThemes
        assertEquals(19, packs.size)
        val (simple, others) = packs.partition { it.file == "简蓝" }
        assertEquals(2, simple.size)
        simple.forEach { assertNull("${it.name}: its own block", SceneBar.of(ctx, it).first.radius) }
        val none = mutableListOf<String>()
        for (pack in others) {
            val look = SceneBar.of(ctx, pack)
            val ground = Argb(pack.backgroundColor)
            val behind = when (val b = look.base) {
                is BarLook.Base.Solid -> over(b.color, ground)
                is BarLook.Base.Picture -> over(b.fallback, ground)
                null -> ground
            }
            val words = look.first.color
            val fill = look.first.fill
            if (fill == null) {
                none += pack.name
                continue
            }
            val on = over(fill, behind)
            val ratio = contrast(on, behind)
            assertTrue("${pack.name}: $fill on $behind, $ratio to 1", ratio >= 1.2)
            // 3:1, or no worse than on the bar where that was lower; a channel's rounding off
            val read = contrast(words, on)
            assertTrue("${pack.name}: words $read on the block, ${contrast(words, behind)} on the bar", read >= minOf(3.0, contrast(words, behind)) - 0.01)
        }
        // their light bars too near their words for any tint seen to keep them reading (1.96, 1.59, 2.69, 2.83 before)
        assertEquals(listOf("橙风#light", "清心#light", "机械键帽#light", "奶油"), none)
    }

    private fun over(top: Argb, under: Argb): Argb {
        val a = top.alpha / 255.0
        fun mix(t: Int, u: Int) = (t * a + u * (1 - a)).roundToInt()
        return Argb.of(255, mix(top.red, under.red), mix(top.green, under.green), mix(top.blue, under.blue))
    }

    private fun contrast(x: Argb, y: Argb): Double {
        fun lin(v: Int) = (v / 255.0).let { if (it <= 0.04045) it / 12.92 else ((it + 0.055) / 1.055).pow(2.4) }
        fun lum(c: Argb) = 0.2126 * lin(c.red) + 0.7152 * lin(c.green) + 0.0722 * lin(c.blue)
        return (maxOf(lum(x), lum(y)) + 0.05) / (minOf(lum(x), lum(y)) + 0.05)
    }

    // a translucent colour read back off a bitmap (premultiplied): each channel within one
    private fun near(want: Int, got: Int, what: String = "") {
        val ok = (0..3).all { abs((want ushr (it * 8) and 0xFF) - (got ushr (it * 8) and 0xFF)) <= 1 }
        assertTrue("$what ${Integer.toHexString(want)} vs ${Integer.toHexString(got)}", ok)
    }

    @Test
    fun aCandidatesFontIsNamedAsTheKeys() {
        val shown = ThemeManager.shownLook(ThemeManager.activeTheme)
        val look = shown.copy(text = shown.text.copy(keyFont = "/t/k.ttf", candidateFont = "/t/c.ttf", candidateWeight = 700))
        assertEquals("/t/c.ttf", SceneFonts.path(look, LookTheme.CANDIDATE_FONT))
        // one font, not two alike: the bar's for `candidate` (SceneBar.typeface) is the code's (ThemeAssets.candidateTypeface)
        assertSame(
            ThemeAssets.candidateTypeface(look),
            ThemeAssets.typeface(look, SceneFonts.path(look, LookTheme.CANDIDATE_FONT), look.text.candidateWeight),
        )
        assertEquals("/t/k.ttf", SceneFonts.path(look, LookTheme.KEY_FONT))
        assertNull(SceneFonts.path(look, "system"))
        assertNull(SceneFonts.path(look, "kai"))
    }

    @Test
    fun theBarsLookIsWorkedOutOnceWhileTheSame() {
        val first = SceneBar.of(ctx, ThemeManager.activeTheme)
        assertSame(first, SceneBar.of(ctx, ThemeManager.activeTheme))
        themes.styled(CAPSULES)
        val capsules = SceneBar.of(ctx, ThemeManager.activeTheme)
        assertTrue(capsules !== first)
        assertEquals(0xFF00897B.toInt(), capsules.first.fill!!.value)
    }

    // 空格上屏联想词: the prediction space takes drawn as the first, past an emoji; none when space is a space
    @Test
    @Uat("PY-160", "KB-128")
    fun theBarDrawsAsFirstTheOneItIsToldLeads() {
        themes.styled(CAPSULES)
        KeyboardHarness().use { h ->
            h.start()
            h.api.candidates = WORDS.map { CandidateWord("", it, "") }.toTypedArray()
            fun firsts() = items(bar(h)).filter { runs(text(it)).last().second == WHITE }.map { text(it).text.toString().substringAfter(' ') }
            fun leads(lead: Int): List<String> {
                h.emit(HostEvent.Candidates(WORDS.size, h.api.candidates.toList(), predicting = true, lead = lead))
                h.after(300)
                h.relayout()
                return firsts()
            }
            assertEquals(listOf(WORDS[1]), leads(1))
            assertEquals(emptyList<String>(), leads(-1))
            assertEquals(listOf(WORDS[0]), leads(0))
            // 联想 just come: a space is a space for 0.3 s, the first drawn only then
            h.emit(HostEvent.Candidates(WORDS.size, h.api.candidates.toList(), predicting = true, lead = 1, leadIn = 300))
            h.after(100)
            h.relayout()
            assertEquals(emptyList<String>(), firsts())
            h.after(300)
            h.relayout()
            assertEquals(listOf(WORDS[1]), firsts())
        }
    }

    @Test
    fun aHolderBoundElsewhereTakesThatPlacesLook() {
        themes.styled(CAPSULES)
        val holder = CandidateViewHolder(CandidateItemUi(ctx, ThemeManager.activeTheme))
        val word = CandidateWord("", "你", "")
        holder.update(0, word)
        assertEquals(listOf("1 " to BLUE, "你" to WHITE), runs(text(holder.ui.root as ViewGroup)))
        // the same candidate, now second: its number and the plain look
        holder.update(1, word)
        assertEquals(listOf("2 " to BLUE, "你" to INK), runs(text(holder.ui.root as ViewGroup)))
        assertEquals("你", text(holder.ui.root as ViewGroup).contentDescription.toString())
        // let go of, then bound to nothing and to the first: nothing left of the second, drawn or read out
        holder.clear()
        holder.update(1, CandidateWord.Empty)
        assertEquals("2 ", text(holder.ui.root as ViewGroup).text.toString())
        assertEquals("", text(holder.ui.root as ViewGroup).contentDescription.toString())
        holder.clear()
        holder.update(0, word)
        assertEquals(listOf("1 " to BLUE, "你" to WHITE), runs(text(holder.ui.root as ViewGroup)))
        assertEquals("你", text(holder.ui.root as ViewGroup).contentDescription.toString())
        // with no labels, third to fourth is no change: not drawn again
        themes.styled("<style select=\"candidate\" color=\"#263238\"/>")
        val plain = CandidateViewHolder(CandidateItemUi(ctx, ThemeManager.activeTheme))
        plain.update(2, word)
        val shown = text(plain.ui.root as ViewGroup).text
        plain.update(3, word)
        assertTrue(shown === text(plain.ui.root as ViewGroup).text)
    }

    // structure, not pixels: each box within a pixel and each colour as the engine lays its sample bar for the theme page
    // (bar_sample.rs, written out here); a bar with more behind stretches each candidate, no narrower
    @Test
    fun theBarsViewsAreTheEnginesSampleBar() {
        for ((name, styles) in listOf("none" to null, "capsules" to CAPSULES, "dotted" to DOTTED)) {
            for (stretched in listOf(false, true)) {
                if (styles == null) themes.real() else themes.styled(styles)
                sampleBar("$name stretched=$stretched", stretched)
            }
        }
    }

    private fun sampleBar(what: String, stretched: Boolean) = KeyboardHarness().use { h ->
        h.start()
        val samples = listOf("幽默" to "", "油墨" to "yóu mò", "有" to "")
        h.shown(samples.map { (words, comment) -> CandidateWord("", words, comment) }, total = if (stretched) samples.size + 1 else samples.size)
        val rv = bar(h)
        val items = items(rv)
        val theme = ThemeManager.activeTheme
        val look = SceneBar.of(h.service, theme)
        val density = h.service.resources.displayMetrics.density
        fun px(dp: Double) = (dp * density).toInt()
        val paddingDp = KawaiiBarComponent.candidatePaddingDp().toDouble()
        val (padLeft, padRight) = px(look.padding?.left ?: paddingDp) to px(look.padding?.right ?: paddingDp)
        val measurer = AndroidTextMeasurer(SceneFonts(ThemeManager.shownLook(theme)))
        assertEquals(what, samples.size, items.size)
        var x = 0
        for ((i, s) in samples.withIndex()) {
            val item = look.candidate(first = i == 0, selected = false)
            val label = look.labelStyle?.of(i).orEmpty()
            val runs = listOf(if (label.isEmpty()) "" to 0 else "$label " to item.labelColor.value, s.first to item.color.value, if (s.second.isEmpty()) "" to 0 else " ${s.second}" to item.commentColor.value)
                .filter { it.first.isNotEmpty() }
            val text = runs.joinToString("") { it.first }
            val wide = ceil(measurer.measure(text, item.font ?: "system", item.weight ?: 400, text(items[i]).textSize.toDouble()).advance).toInt()
            val width = maxOf(wide + padLeft + padRight, px(CandidateSpacing.TOUCH_FLOOR_DP.toDouble()))
            val v = items[i]
            val box = "$what $i: $x+$width vs ${v.left - items[0].left}+${v.width}"
            if (stretched) {
                assertTrue(box, v.width >= width - 1)
            } else {
                assertTrue(box, abs(x - (v.left - items[0].left)) <= 1 && abs(width - v.width) <= 1)
            }
            item.fill?.let { near(it.value, drawn(v).getPixel(v.width / 2, px((item.inset ?: look.inset).top) + 2), "$what $i's fill") }
            assertEquals("$what $i's text", runs.map { (t, c) -> t.trim() to c }, runs(text(v)).map { (t, c) -> t.trim() to c })
            assertEquals("$what $i's whole text", text, text(v).text.toString())
            x += width + px(look.gapDp) + maxOf(1, px(1.0))
        }
    }

    companion object {
        private val WORDS = listOf("你", "呢", "那", "拿", "哪")
        private const val WHITE = 0xFFFFFFFF.toInt()
        private const val INK = 0xFF263238.toInt()
        private const val BLUE = 0xFF1565C0.toInt()
        private const val ACCENT = 0xFF00897B.toInt()
        private const val BASE = 0xFFECEFF1.toInt()
        private const val PANEL = 0xFFCFD8DC.toInt()
        private const val SELECTED = 0xFFFFEB3B.toInt()
        private const val SELECTED_FILL = 0xFF3E2723.toInt()

        private val CAPSULES = """
            <style select="bar" fill="#eceff1"/>
            <style select="candidate" fill="#ffffff" color="#263238" radius="50%" inset="6dp 2dp" gap="4dp" label-style="number"/>
            <style select="candidate:first" fill="#00897b" color="#ffffff"/>
            <style select="candidate label" color="#1565c0"/>
            <style select="candidate:selected" fill="#3e2723" color="#ffeb3b"/>
            <style select="candidates-divider" fill="transparent"/>
            <style select="candidates-panel" fill="#cfd8dc"/>
        """.trimIndent()

        private val DOTTED = """
            <style select="candidate" label-style="dot" padding="0 14dp" weight="700"/>
            <style select="candidate comment" color="#c62828"/>
        """.trimIndent()
    }
}
