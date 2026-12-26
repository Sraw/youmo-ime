/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.candidates

import android.content.Context
import android.graphics.Color
import android.graphics.Typeface
import android.graphics.drawable.ColorDrawable
import android.graphics.drawable.Drawable
import android.graphics.drawable.GradientDrawable
import android.graphics.drawable.LayerDrawable
import android.graphics.drawable.ShapeDrawable
import android.graphics.drawable.StateListDrawable
import android.graphics.drawable.shapes.RectShape
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemeAssets
import org.fcitx.fcitx5.android.data.theme.ThemeManager
import org.fcitx.fcitx5.android.engine.rs.RustBar
import org.fcitx.fcitx5.android.input.ThemePictureDrawable
import org.fcitx.fcitx5.android.input.bar.KawaiiBarComponent
import org.fcitx.fcitx5.android.input.keyboard.KeyboardArea
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneFonts
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneThemes
import org.fcitx.fcitx5.android.input.keyboard.canvas.SceneWindow
import org.fcitx.fcitx5.android.input.theme.ThemeColors
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.engine.BarSample
import org.fcitx.fcitx5.android.scene.engine.CandidateLook
import org.fcitx.fcitx5.android.scene.engine.PreeditLook
import org.fcitx.fcitx5.android.scene.engine.ToolIconSizes
import org.fcitx.fcitx5.android.scene.engine.ToolbarLook
import org.fcitx.fcitx5.android.scene.look.BarBase
import org.fcitx.fcitx5.android.scene.look.LookTheme
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Inset
import org.fcitx.fcitx5.android.scene.theme.Radius
import org.fcitx.fcitx5.android.scene.theme.Theme as SceneTheme
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.pressHighlightDrawable
import splitties.dimensions.dp
import kotlin.math.max

/**
 * The candidate bar and the expanded candidates as the theme has them. A theme that sets none of it has
 * the engine's defaults: the bar as before. A look that made no theme has that bar worked out here ([plain]).
 */
object SceneBar {

    /** Not floating: the bar the same over a floating keyboard and a docked one. */
    fun of(context: Context, theme: Theme): BarLook {
        val look = ThemeManager.shownLook(theme)
        val file = SceneThemes.of(theme, look)
        val scenes = SceneWindow.scenes(context, theme)
        val block = ThemeManager.prefs.candidateFirstBlock.getValue()
        // asked for by each tool button as it is made: worked out once while the same
        shownBar?.takeIf { it.isFor(theme, look, file, scenes, block) }?.let { return it.bar }
        val bar = file?.let { BarLook.of(SceneThemes.cascades(it), scenes, block) } ?: plain(theme, block)
        shownBar = ShownBar(theme, look, file, scenes, block, bar)
        return bar
    }

    private class ShownBar(val theme: Theme, val shown: ThemeLook, val file: SceneTheme?, val scenes: Set<String>, val block: Boolean, val bar: BarLook) {
        fun isFor(theme: Theme, shown: ThemeLook, file: SceneTheme?, scenes: Set<String>, block: Boolean) =
            this.theme === theme && this.shown === shown && this.file === file && this.scenes == scenes && this.block == block
    }

    private var shownBar: ShownBar? = null

    fun plain(theme: Theme, block: Boolean): BarLook {
        val look = ThemeManager.shownLook(theme)
        val press = Argb(theme.keyPressHighlightColor)
        val font = LookTheme.candidateFont(look.text)
        val plain = CandidateLook(
            fill = null, pressed = press, color = Argb(theme.candidateTextColor), labelColor = Argb(theme.candidateLabelColor),
            commentColor = Argb(theme.candidateCommentColor), font = font?.first, weight = font?.second,
        )
        val active = Argb(theme.genericActiveForegroundColor)
        val selected = CandidateLook(
            fill = Argb(theme.genericActiveBackgroundColor), pressed = press, color = active, labelColor = active,
            commentColor = active, font = font?.first, weight = font?.second,
        )
        val bar = Argb(look.palette.barColor)
        // a translucent bar over the keyboard's, both over an opaque ground, as the engine has it
        val ground = BarLook.over(Argb(theme.backgroundColor), Argb(if (theme.isDark) OPAQUE_BLACK else OPAQUE_WHITE))
        val behind = if (look.bar == BarBase.Transparent) ground else BarLook.over(bar, ground)
        return BarLook(
            base = when (val b = look.bar) {
                BarBase.Transparent -> null
                BarBase.Color -> BarLook.Base.Solid(bar)
                is BarBase.Picture -> BarLook.Base.Picture(b.blurDp.toDouble(), b.brightness.toDouble(), null, bar)
            },
            plain = plain, first = if (block) BarLook.blocked(plain, Argb(theme.accentKeyBackgroundColor), behind, plain.color) else plain,
            selected = selected, firstSelected = selected,
            radius = Radius(List(CORNERS) { 0.0 }), inset = Inset(0.0, 0.0, 0.0, 0.0), padding = null, gapDp = 0.0, labelStyle = null,
            divider = Argb(theme.dividerColor),
            panel = ThemeColors.panel(look.palette, look.keys)?.let(::Argb),
            preedit = PreeditLook(Argb(theme.keyTextColor), Argb(theme.keyTextColor), null),
            toolbar = ToolbarLook(
                fill = null, radius = null, icon = Argb(look.palette.toolbarIconColor), pressed = press, onFill = null,
                onIcon = Argb(theme.accentKeyBackgroundColor),
            ),
        )
    }

    /** The icon [name]'s size (null: one no theme's icon replaces), % of the app's. */
    fun iconPercent(sizes: ToolIconSizes, name: String?): Double {
        if (name == null || sizes.rules.isEmpty()) return sizes.all
        return RustBar.iconPercent(name, sizes.rules.joinToString("\n") { "${it.name}\t${it.scenes}\t${it.percent}" }) ?: sizes.all
    }

    // asked for by every view on the bar as it is made
    private var shownHeight: Triple<Any?, Set<String>, Double>? = null

    /** 100 for a theme setting none. */
    fun heightPercent(context: Context = appContext): Double =
        heightPercent(KeyboardArea.landscape(context))

    fun heightPercent(landscape: Boolean): Double {
        val theme = ThemeManager.activeTheme
        val scenes = SceneWindow.scenes(landscape, theme)
        // another look, or the same made anew, another file
        val file = SceneThemes.of(theme, ThemeManager.shownLook(theme))
        shownHeight?.let { (f, s, h) -> if (f === file && s == scenes) return h }
        val h = file?.let { BarLook.of(SceneThemes.cascades(it), scenes).heightPercent } ?: FULL
        shownHeight = Triple(file, scenes, h)
        return h
    }

    private const val FULL = 100.0

    fun background(bar: BarLook): Drawable? = when (val b = bar.base) {
        null -> null
        is BarLook.Base.Solid -> ColorDrawable(b.color.value)
        is BarLook.Base.Picture -> ThemePictureDrawable(b.blurDp.toInt(), b.brightness.toInt(), b.over?.value ?: 0, b.fallback.value)
    }

    /** None set: the pressed colour over the whole cell alone. */
    fun candidateBackground(context: Context, bar: BarLook, c: CandidateLook, pressable: Boolean = true): Drawable? {
        val radius = c.radius ?: bar.radius
        val inset = c.inset ?: bar.inset
        val plain = radius == SQUARE && inset == NO_INSET && c.fill == null
        if (plain) return if (pressable) pressHighlightDrawable(c.pressed.value) else null
        fun shape(color: Argb) = inset(context, inset, shape(context, radius, color))
        if (!pressable) return c.fill?.let(::shape)
        return StateListDrawable().apply {
            addState(PRESSED, LayerDrawable(listOfNotNull(c.fill?.let(::shape), shape(c.pressed)).toTypedArray()))
            addState(intArrayOf(), c.fill?.let(::shape) ?: ColorDrawable(Color.TRANSPARENT))
        }
    }

    /** Its name read as the keys' are (`SceneFonts`); none set, the system's at 400. Null: the default typeface. */
    fun typeface(theme: Theme, c: CandidateLook): Typeface? {
        val look = ThemeManager.shownLook(theme)
        return ThemeAssets.typeface(look, SceneFonts.path(look, c.font ?: SYSTEM), c.weight ?: NORMAL)
    }

    fun shape(context: Context, radius: Radius, color: Argb): GradientDrawable = GradientDrawable().apply {
        setColor(color.value)
        if (radius.half) {
            // GradientDrawable keeps each corner to half the shorter side
            cornerRadius = Float.MAX_VALUE
        } else {
            // top left, top right, bottom right, bottom left: each corner its x and y
            cornerRadii = radius.corners.flatMap { listOf(it.toFloat() * density(context), it.toFloat() * density(context)) }.toFloatArray()
        }
    }

    /** Px: the theme's, else the app's of 候选字号. */
    fun padding(context: Context, bar: BarLook): Pair<Int, Int> {
        val p = bar.padding ?: KawaiiBarComponent.candidatePaddingDp().toDouble().let { Inset(0.0, it, 0.0, it) }
        return px(context, p.left) to px(context, p.right)
    }

    /** Empty where nothing. */
    fun label(style: BarLook.LabelStyle?, index: Int): String = BarSample.label(style, index).let { if (it.isEmpty()) it else "$it " }

    fun px(context: Context, dp: Double): Int = (dp * density(context)).toInt()

    /** Between two candidates, as wide as a dp; a bar with none drawn keeps its room. */
    fun divider(context: Context, bar: BarLook): Drawable = ShapeDrawable(RectShape()).apply {
        val intrinsicSize = max(1, context.dp(1))
        intrinsicWidth = intrinsicSize
        intrinsicHeight = intrinsicSize
        paint.color = bar.divider?.value ?: Color.TRANSPARENT
    }

    private fun density(context: Context) = context.resources.displayMetrics.density

    // a layer's inset, not an InsetDrawable's: that reports its inset as padding, which a view takes for its own
    private fun inset(context: Context, i: Inset, d: Drawable): Drawable =
        if (i == NO_INSET) d else LayerDrawable(arrayOf(d)).apply { setLayerInset(0, px(context, i.left), px(context, i.top), px(context, i.right), px(context, i.bottom)) }

    private const val CORNERS = 4
    private const val OPAQUE_BLACK = 0xFF000000.toInt()
    private const val OPAQUE_WHITE = 0xFFFFFFFF.toInt()
    private const val NORMAL = 400
    private const val SYSTEM = "system"
    private val SQUARE = Radius(List(CORNERS) { 0.0 })
    private val NO_INSET = Inset(0.0, 0.0, 0.0, 0.0)
    private val PRESSED = intArrayOf(android.R.attr.state_pressed)
}
