/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import android.graphics.Rect
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.graphics.drawable.StateListDrawable
import android.text.Spanned
import android.text.StaticLayout
import android.text.TextPaint
import android.text.style.UnderlineSpan
import android.view.View
import android.widget.ImageView
import android.widget.TextView
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.Uat
import org.fcitx.fcitx5.android.assertRows
import org.fcitx.fcitx5.android.core.FormattedText
import org.fcitx.fcitx5.android.core.TextFormatFlag
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.reading.ReadingStyle
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.engine.rs.RustMotion
import org.fcitx.fcitx5.android.host.HostEvent
import org.fcitx.fcitx5.android.input.KeyboardHarness
import org.fcitx.fcitx5.android.input.bar.ui.CandidateUi
import org.fcitx.fcitx5.android.input.bar.ui.IdleUi
import org.fcitx.fcitx5.android.input.bar.ui.ToolButton
import org.fcitx.fcitx5.android.input.candidates.SceneBar
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyle
import org.fcitx.fcitx5.android.input.keyboard.OneHanded
import org.fcitx.fcitx5.android.input.keyboard.TextKeyboard
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemesRule
import org.fcitx.fcitx5.android.input.preedit.PreeditUi
import org.fcitx.fcitx5.android.uat.PrefsRule
import org.fcitx.fcitx5.android.utils.borderlessRippleDrawable
import org.fcitx.fcitx5.android.utils.circlePressHighlightDrawable
import org.fcitx.fcitx5.android.utils.motionSettings
import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode

/** The bar's height (`bar height=`) and its share of the keyboard's, docked and floating; the toolbar's buttons and the code as the theme has them. */
@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class BarToolbarThemeTest {

    @get:Rule
    val prefs = PrefsRule()

    @get:Rule
    val themes = SceneThemesRule()

    private val ctx get() = RuntimeEnvironment.getApplication()

    private fun dp(v: Int) = (v * ctx.resources.displayMetrics.density).toInt()

    private fun heights(floating: Boolean, oneHanded: Boolean = false): Pair<Int, Int> {
        when {
            floating -> prefs.setStyle(KeyboardStyle.FLOATING)
            oneHanded -> prefs.setStyle(KeyboardStyle.ONE_HANDED, side = OneHanded.Right)
            else -> prefs.setStyleDefault()
        }
        return KeyboardHarness().use { h ->
            h.start()
            h.after(1000)
            h.inputView.kawaiiBar.view.height to KeyboardHarness.find<TextKeyboard>(h.inputView)!!.height
        }
    }

    @Test
    fun noneSetIsTheBarOfBefore() {
        val theme = ThemeManager.activeTheme
        assertEquals(100.0, SceneBar.heightPercent(), 0.0)
        assertEquals(RustBar.heightDp(ThemeManager.prefs.candidateTextSize.getValue(), ReadingStyle.OFF, 100.0), KawaiiBarComponent.heightDp())
        val button = ToolButton(ctx, R.drawable.ic_clipboard, theme)
        val press = theme.keyPressHighlightColor
        val asEver = if (RustMotion.animates(motionSettings())) borderlessRippleDrawable(press, 1) else circlePressHighlightDrawable(press)
        assertEquals(asEver::class, button.background::class)
        assertEquals(ThemeManager.shownLook(theme).palette.toolbarIconColor, button.iconTint)
        button.setOn(true)
        assertEquals(theme.accentKeyBackgroundColor, button.iconTint)
        val ui = PreeditUi(ctx, theme)
        ui.update(panel())
        val up = text(ui)
        assertEquals(theme.keyTextColor, up.currentTextColor)
        assertTrue("fcitx's own underline", (up.text as Spanned).getSpans(0, up.text.length, UnderlineSpan::class.java).isNotEmpty())
    }

    @Test
    fun theBarsHeightIsTheThemesTheKeysKeepTheirs() {
        val (bar, keys) = heights(floating = false)
        val (floatingBar, floatingKeys) = heights(floating = true)
        themes.styled("<style select=\"bar\" height=\"120%\"/>")
        assertEquals(120.0, SceneBar.heightPercent(), 0.0)
        assertEquals(48, KawaiiBarComponent.heightDp(ctx))
        // docked: the bar taller, the keys as they were (the cap not reached)
        val (tall, tallKeys) = heights(floating = false)
        assertEquals(dp(48), tall)
        assertEquals(dp(40), bar)
        assertEquals(keys, tallKeys)
        val (floatingTall, floatingTallKeys) = heights(floating = true)
        assertEquals(dp(48), floatingTall)
        assertEquals(dp(40), floatingBar)
        assertEquals(floatingKeys, floatingTallKeys)
        val (oneHandedTall, oneHandedKeys) = heights(floating = false, oneHanded = true)
        assertEquals(dp(48), oneHandedTall)
        assertEquals(keys, oneHandedKeys)
        themes.styled("<style select=\"bar\" height=\"80%\"/>")
        assertEquals(32, KawaiiBarComponent.heightDp(ctx))
        val (short, shortKeys) = heights(floating = false)
        assertEquals(dp(32), short)
        assertEquals(keys, shortKeys)
    }

    @Test
    @Config(qualifiers = "w851dp-h393dp-land-440dpi")
    fun aSceneHasItsOwnHeight() {
        themes.styled("<style select=\"bar\" height=\"120%\"/>", "<style select=\"@landscape bar\" height=\"90%\"/>")
        assertEquals(90.0, SceneBar.heightPercent(ctx), 0.0)
        assertEquals(36, KawaiiBarComponent.heightDp(ctx))
    }

    // the px of each button's image, in the row at rest or open
    private fun icon(b: ToolButton): Int = (0 until b.childCount).map(b::getChildAt).filterIsInstance<ImageView>().single().layoutParams.width

    @Test
    @Uat("TB-443")
    fun eachButtonsIconIsItsOwnSizeAndNothingElseMoves() {
        class Bar(val icons: Map<String, Int>, val places: List<List<Int>>, val height: Int)
        fun bar(): Bar = KeyboardHarness().use { h ->
            h.start()
            h.after(1000)
            val idle = KawaiiBarComponent::class.java.getDeclaredMethod("getIdleUi").apply { isAccessible = true }.invoke(h.inputView.kawaiiBar) as IdleUi
            fun b(x: ToolbarButton) = idle.button(x)
            val all = mapOf("menu" to idle.menuButton, "emoji" to b(ToolbarButton.Emoji), "voice" to b(ToolbarButton.Voice), "undo" to b(ToolbarButton.Undo))
            Bar(all.mapValues { icon(it.value) }, all.values.map { listOf(it.left, it.width, it.height) }, h.inputView.kawaiiBar.view.height)
        }
        val before = bar()
        assertEquals(setOf(dp(20)), before.icons.values.toSet())
        themes.styled(
            "<style select=\"toolbar\" height=\"120%\"/>", "<style select=\"toolbar/emoji\" height=\"140%\"/>",
            "<style select=\"toolbar/voice\" height=\"80%\"/>", "<style select=\"toolbar/toolbar-expand\" height=\"100%\"/>",
        )
        val after = bar()
        assertEquals(mapOf("menu" to dp(20), "emoji" to dp(28), "voice" to dp(16), "undo" to dp(24)), after.icons)
        assertEquals(before.places, after.places)
        assertEquals(before.height, after.height)
    }

    @Test
    @Uat("TB-443")
    fun aStatesIconKeepsTheButtonsSizeUnlessWrittenApart() {
        themes.styled("<style select=\"toolbar/key-sound-off\" height=\"140%\"/>", "<style select=\"toolbar/lock\" height=\"80%\"/>", "<style select=\"toolbar/lock-open\" height=\"120%\"/>")
        val theme = ThemeManager.activeTheme
        val b = ToolButton(ctx, BarIcons.KEY_SOUND, theme).apply { fitIcon() }
        assertEquals(dp(28), icon(b))
        b.setOn(false, BarIcons.KEY_SOUND_OFF)
        assertEquals(dp(28), icon(b))
        b.setIcon(BarIcons.LOCK)
        assertEquals(dp(16), icon(b))
        b.setIcon(BarIcons.LOCK_OPEN)
        assertEquals(dp(24), icon(b))
        // the bar low, the slot narrow
        b.fitIcon(rowPx = dp(24))
        assertEquals(dp(24) - dp(6), icon(b))
        b.fitIcon(cellPx = dp(20))
        assertEquals(dp(20) - dp(6), icon(b))
        // the title row's and the candidates'
        assertEquals(dp(20), icon(CandidateUi(ctx, theme, View(ctx)).expandButton))
        themes.styled("<style select=\"toolbar/candidates-collapse\" height=\"140%\"/>")
        assertEquals(dp(28), icon(CandidateUi(ctx, ThemeManager.activeTheme, View(ctx)).expandButton))
    }

    @Test
    fun theCapReachedTheKeysGiveTheBarItsRoom() {
        // 90% asked: the 120 dp floor binds, so a taller bar is the keys' loss
        val keyboard = AppPrefs.getInstance().keyboard
        prefs.set(keyboard.keyboardHeightFollowTheme, false)
        prefs.set(keyboard.keyboardHeightPercent, 90)
        val keys = KeyboardArea.keysHeight(ctx, 0)
        assertTrue(keys < KeyboardArea.requestedHeight(ctx))
        themes.styled("<style select=\"bar\" height=\"140%\"/>")
        assertEquals(keys - (dp(56) - dp(40)), KeyboardArea.keysHeight(ctx, 0))
    }

    @Test
    @Uat("TB-56")
    fun theToolbarAndTheCodeAreTheThemes() {
        themes.styled(
            "<style select=\"toolbar\" fill=\"#ffeeeeee\" radius=\"8dp\" icon-color=\"#ff445566\"/>",
            "<style select=\"toolbar:selected\" fill=\"#ff112233\" icon-color=\"#ffffffff\"/>",
            "<style select=\"preedit\" color=\"#ff112233\" underline=\"2dp #ffff0000\" cursor-color=\"#ff00ff00\"/>",
        )
        val theme = ThemeManager.activeTheme
        val button = ToolButton(ctx, R.drawable.ic_clipboard, theme)
        assertEquals(0xFF445566.toInt(), button.iconTint)
        // off: its fill of 8dp corners; pressed the overlay over it
        val press = theme.keyPressHighlightColor
        assertEquals(listOf(listOf(0xFFEEEEEE.toInt(), press), listOf(0xFFEEEEEE.toInt())), fills(button))
        assertEquals(dp(8).toFloat(), (states(button).last() as GradientDrawable).cornerRadii!![0], 1f)
        button.setOn(true)
        assertEquals(0xFFFFFFFF.toInt(), button.iconTint)
        assertEquals(listOf(listOf(0xFF112233.toInt(), press), listOf(0xFF112233.toInt())), fills(button))
        val ui = PreeditUi(ctx, theme)
        ui.update(panel())
        val up = text(ui)
        assertEquals(0xFF112233.toInt(), up.currentTextColor)
        val s = up.text as Spanned
        assertTrue("drawn by the view, not the span", s.getSpans(0, s.length, UnderlineSpan::class.java).isEmpty())
        assertEquals(1, s.getSpans(0, s.length, PreeditUi.ThemedUnderline::class.java).size)
        themes.styled("<style select=\"preedit\" underline=\"none\"/>")
        val none = PreeditUi(ctx, ThemeManager.activeTheme).also { it.update(panel()) }
        val t = text(none).text as Spanned
        assertTrue(t.getSpans(0, t.length, UnderlineSpan::class.java).isEmpty() && t.getSpans(0, t.length, PreeditUi.ThemedUnderline::class.java).isEmpty())
    }

    // 形 at the words' end: a function key's block, so it is not read as one more word; a theme's own toolbar fill wins
    @Test
    fun theAuxCodesButtonIsAFunctionKeysBlockUnlessTheToolbarHasAFill() {
        fun blocks(button: ToolButton): List<List<Int>> = states(button).map { d ->
            fun flat(d: Drawable): List<Drawable> = if (d is LayerDrawable) (0 until d.numberOfLayers).flatMap { flat(d.getDrawable(it)) } else listOf(d)
            flat(d).map { (it as GradientDrawable).color!!.defaultColor }
        }
        val theme = ThemeManager.activeTheme
        val press = theme.keyPressHighlightColor
        val aux = CandidateUi(ctx, theme, View(ctx)).auxCodeButton
        assertEquals(listOf(listOf(theme.altKeyBackgroundColor, press), listOf(theme.altKeyBackgroundColor)), blocks(aux))
        assertEquals(theme.altKeyTextColor, aux.iconTint)
        aux.setOn(true)
        assertEquals(listOf(listOf(theme.accentKeyBackgroundColor, press), listOf(theme.accentKeyBackgroundColor)), blocks(aux))
        assertEquals(theme.accentKeyTextColor, aux.iconTint)
        themes.styled("<style select=\"toolbar\" fill=\"#ffeeeeee\" radius=\"8dp\" icon-color=\"#ff445566\"/>")
        val styled = CandidateUi(ctx, ThemeManager.activeTheme, View(ctx)).auxCodeButton
        assertEquals(0xFF445566.toInt(), styled.iconTint)
        assertEquals(listOf(listOf(0xFFEEEEEE.toInt(), press), listOf(0xFFEEEEEE.toInt())), fills(styled))
    }

    @Test
    fun aSelectedFillAloneLeavesTheButtonsOffAsEver() {
        themes.styled("<style select=\"toolbar:selected\" fill=\"#ff112233\"/>", "<style select=\"toolbar:pressed\" overlay=\"#30000000\"/>")
        val button = ToolButton(ctx, R.drawable.ic_clipboard, ThemeManager.activeTheme)
        assertFalse(button.background is StateListDrawable)
        button.setOn(true)
        assertEquals(listOf(listOf(0xFF112233.toInt(), 0x30000000), listOf(0xFF112233.toInt())), fills(button))
        assertTrue(states(button).last() is ToolButton.Circle)
    }

    @Test
    fun theFillAndThePressAreNoTallerThanTheirMostInTheMiddle() {
        themes.styled("<style select=\"toolbar\" fill=\"#ffeeeeee\" radius=\"8dp\"/>")
        val background = ToolButton(ctx, R.drawable.ic_clipboard, ThemeManager.activeTheme).apply { backgroundMaxPx = 100 }.background
        fun row(height: Int, drawn: Rect, vararg state: Int): () -> Unit = {
            background.state = state
            background.setBounds(0, 0, 90, height)
            assertEquals(drawn, background.current.bounds)
        }
        assertRows(
            "as high as the bar" to row(100, Rect(0, 0, 90, 100)),
            "over the code row too" to row(261, Rect(0, 80, 90, 180)),
            "over the code row too, pressed" to row(261, Rect(0, 80, 90, 180), android.R.attr.state_pressed),
        )
    }

    @Test
    fun noRadiusIsACircleInTheMiddle() {
        val c = ToolButton.Circle(0)
        c.setBounds(0, 0, 100, 40)
        assertEquals(Rect(30, 0, 70, 40), c.bounds)
    }

    @Test
    fun anUnderlineGoesToEachLinesEndNotPastAWrap() {
        val paint = TextPaint().apply { textSize = 20f }
        // "aaaa bbbb" wrapped after "aaaa ": the span ending at the wrap draws nothing on the next line
        val ltr = StaticLayout.Builder.obtain("aaaa bbbb", 0, 9, paint, paint.measureText("aaaa ").toInt() + 1).build()
        assertEquals(2, ltr.lineCount)
        val first = PreeditUi.PreeditTextView.segments(ltr, 0, 5)
        assertEquals(listOf(0), first.map { it.line })
        val across = PreeditUi.PreeditTextView.segments(ltr, 2, 7)
        assertEquals(listOf(0, 1), across.map { it.line })
        // the space it wrapped at underlined too, which the line's right (its ink's) leaves out
        assertEquals(paint.measureText("aaaa "), across[0].right, 0.5f)
        assertTrue(across[0].right > ltr.getLineRight(0) + 1)
        assertEquals(ltr.getLineLeft(1), across[1].left, 0.5f)
        val hebrew = "\u05d0\u05d0\u05d0\u05d0 \u05d1\u05d1\u05d1\u05d1"
        val rtl = StaticLayout.Builder.obtain(hebrew, 0, 9, paint, paint.measureText(hebrew.take(5)).toInt() + 1).build()
        assertEquals(2, rtl.lineCount)
        val back = PreeditUi.PreeditTextView.segments(rtl, 2, 7)
        assertEquals(rtl.getPrimaryHorizontal(0) - paint.measureText(hebrew.take(5)), back[0].left, 0.5f)
        assertEquals(rtl.getPrimaryHorizontal(2), back[0].right, 0.5f)
    }

    // each state's layers' colours: pressed first
    private fun fills(button: ToolButton): List<List<Int>> = states(button).map { d ->
        val layers = if (d is LayerDrawable) (0 until d.numberOfLayers).map { d.getDrawable(it) } else listOf(d)
        layers.map { (it as GradientDrawable).color!!.defaultColor }
    }

    private fun states(button: ToolButton): List<Drawable> =
        (button.background as StateListDrawable).let { s -> (0 until s.stateCount).map { s.getStateDrawable(it)!! } }

    private fun panel(): HostEvent.InputPanel {
        val empty = FormattedText(emptyArray(), IntArray(0), -1)
        return HostEvent.InputPanel(FormattedText(arrayOf("ni hao"), intArrayOf(TextFormatFlag.Underline.flag), 2), empty, empty)
    }

    private fun text(ui: PreeditUi): TextView = (ui.root as android.view.ViewGroup).getChildAt(0) as TextView
}
