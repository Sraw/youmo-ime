/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.engine

import org.fcitx.fcitx5.android.scene.Icons
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Border
import org.fcitx.fcitx5.android.scene.theme.Cascade
import org.fcitx.fcitx5.android.scene.theme.Cascades
import org.fcitx.fcitx5.android.scene.theme.Fill
import org.fcitx.fcitx5.android.scene.theme.Inset
import org.fcitx.fcitx5.android.scene.theme.Radius
import org.fcitx.fcitx5.android.scene.theme.Selector
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.fcitx.fcitx5.android.scene.theme.Value
import kotlin.math.pow
import kotlin.math.roundToInt

/**
 * The candidate bar and the expanded candidates as the theme has them: the app's views draw them, so the engine works out
 * only what they look like. What a theme does not set is what the app drew before (theme 3.0's colours); with [of]'s
 * block on (首选加底色), the first candidate, the one space commits, has a block ([blocked]) where the theme gives it no fill.
 */
data class BarLook(
    val base: Base?,
    val plain: CandidateLook,
    val first: CandidateLook,
    val selected: CandidateLook,
    val firstSelected: CandidateLook,
    val radius: Radius,
    /** The cell takes the touch whole. */
    val inset: Inset,
    /** Top and bottom do nothing; null: the app's, of 候选字号. */
    val padding: Inset?,
    val gapDp: Double,
    val labelStyle: LabelStyle?,
    val divider: Argb?,
    val panel: Argb?,
    val heightPercent: Double = FULL,
    val preedit: PreeditLook,
    val toolbar: ToolbarLook,
) {
    fun candidate(first: Boolean, selected: Boolean): CandidateLook = when {
        first && selected -> firstSelected
        first -> this.first
        selected -> this.selected
        else -> plain
    }

    sealed interface Base {
        data class Solid(val color: Argb) : Base

        data class Picture(val blurDp: Double, val brightness: Double, val over: Argb?, val fallback: Argb) : Base
    }

    enum class LabelStyle(val xml: String) {
        None("none"), Number("number"), Dot("dot");

        /** What stands before the words of the candidate at [index] (from 0); empty where nothing. */
        fun of(index: Int): String = when (this) {
            Number -> "${index + 1}"
            Dot -> DOT
            None -> ""
        }

        companion object {
            private const val DOT = "•"

            fun of(xml: String): LabelStyle? = entries.firstOrNull { it.xml == xml }
        }
    }

    companion object {
        /** [block]: the first candidate a block where the theme sets it no fill (首选加底色, off unless the app passes its switch). */
        fun of(cascades: Cascades, scenes: Set<String>, block: Boolean = false): BarLook {
            val c = cascades.of(scenes)
            val theme = cascades.theme
            val v = c.of(CANDIDATE)
            val radius = (v["radius"] as? Value.OfRadius)?.radius ?: SQUARE
            val inset = (v["inset"] as? Value.OfInset)?.inset ?: NO_INSET
            val base = base(c.of(BAR)["fill"], theme)
            // a transparent or translucent bar: the keyboard's fill shows through (a picture's taken as its colour); a
            // translucent fill or background is taken over white or black, as the ratios are only of opaque colours
            val under = over(variable(theme, BACKGROUND), if (theme.dark) BLACK else WHITE)
            val ground = solid(c.of(KEYBOARD)["fill"], theme, null)?.let { over(it, under) } ?: under
            val behind = when (base) {
                is Base.Solid -> over(base.color, ground)
                is Base.Picture -> over(base.fallback, ground)
                null -> ground
            }
            fun item(first: Boolean, selected: Boolean) = item(c, theme, first, selected)
            val plain = item(first = false, selected = false)
            val first = item(first = true, selected = false)
            val firstFilled = "fill" in c.of(Selector.Target(CANDIDATE.widget, states = setOf(FIRST)))
            return BarLook(
                base = base,
                plain = plain,
                first = if (block && !firstFilled) blocked(first, variable(theme, ACCENT), behind, plain.color, radius, inset) else first,
                selected = item(first = false, selected = true),
                firstSelected = item(first = true, selected = true),
                radius = radius,
                inset = inset,
                padding = (v["padding"] as? Value.OfInset)?.inset,
                gapDp = (v["gap"] as? Value.Number)?.number ?: 0.0,
                labelStyle = (v["label-style"] as? Value.Word)?.word?.let(LabelStyle::of),
                divider = solid(c.of(DIVIDER)["fill"], theme, variable(theme, DIVIDER_COLOR)),
                panel = solid(c.of(PANEL)["fill"] ?: c.of(KEYBOARD_PANEL)["fill"], theme, null),
                heightPercent = (c.of(BAR)["height"] as? Value.Percent)?.percent ?: FULL,
                preedit = preedit(c, theme),
                toolbar = toolbar(c, theme, scenes),
            )
        }

        /**
         * [look] with the block 首选加底色 draws: the accent's tint, else the candidates' text colour's ([ink]), each made
         * lighter till [look]'s words on it read no worse than 3:1 (or than on the bar, where that was already lower) and
         * the block is still seen against what is [behind] the bar; none where no tint does both. The plain words'
         * colour, not the first's: a theme's highlight colour is often near its bar's. A bar of square, uninset
         * candidates has it rounded and inset, else in the candidates' shape.
         */
        fun blocked(look: CandidateLook, accent: Argb, behind: Argb, ink: Argb, radius: Radius = SQUARE, inset: Inset = NO_INSET): CandidateLook {
            val floor = minOf(READ, contrast(look.color, behind))
            val fill = listOf(accent to ACCENT_TINT, ink to TEXT_TINT).asSequence()
                .flatMap { (c, alpha) -> LIGHTER.asSequence().map { tint(c, alpha * it) } }
                .firstOrNull { t -> over(t, behind).let { on -> contrast(on, behind) >= SEEN && contrast(look.color, on) >= floor } }
                ?: return look
            val plain = radius == SQUARE && inset == NO_INSET
            return look.copy(fill = fill, radius = if (plain) BLOCK_RADIUS else null, inset = if (plain) BLOCK_INSET else null)
        }

        private fun tint(c: Argb, alpha: Double) = Argb.of((c.alpha * alpha).roundToInt(), c.red, c.green, c.blue)

        /** [top] over an opaque [under], as drawn: a translucent bar over the keyboard. */
        fun over(top: Argb, under: Argb): Argb {
            val a = top.alpha / BYTE
            fun mix(t: Int, u: Int) = (t * a + u * (1 - a)).roundToInt()
            return Argb.of(OPAQUE, mix(top.red, under.red), mix(top.green, under.green), mix(top.blue, under.blue))
        }

        // WCAG's ratio of relative luminances
        private fun contrast(a: Argb, b: Argb): Double {
            val la = luminance(a)
            val lb = luminance(b)
            return (maxOf(la, lb) + FLARE) / (minOf(la, lb) + FLARE)
        }

        private fun luminance(c: Argb): Double {
            fun lin(v: Int) = (v / BYTE).let { if (it <= SRGB_KNEE) it / SRGB_SLOPE else ((it + SRGB_OFFSET) / (1 + SRGB_OFFSET)).pow(SRGB_GAMMA) }
            return LUMA_R * lin(c.red) + LUMA_G * lin(c.green) + LUMA_B * lin(c.blue)
        }

        private fun preedit(c: Cascade, theme: Theme): PreeditLook {
            val v = c.of(PREEDIT)
            val color = color(v["color"], theme) ?: variable(theme, KEY_TEXT)
            return PreeditLook(color, color(v["cursor-color"], theme) ?: color, (v["underline"] as? Value.OfBorder)?.border?.let { b ->
                PreeditLook.Underline(b.width, b.color?.takeIf { b != Border.NONE && b.width > 0.0 }?.let(theme::color))
            })
        }

        private fun toolbar(c: Cascade, theme: Theme, scenes: Set<String>): ToolbarLook {
            val v = c.of(TOOLBAR)
            val on = c.stated(TOOLBAR.copy(states = setOf(SELECTED)), SELECTED)
            val fill = solid(v["fill"], theme, null)
            return ToolbarLook(
                fill = fill,
                radius = (v["radius"] as? Value.OfRadius)?.radius,
                icon = color(v["icon-color"], theme) ?: variable(theme, TOOLBAR_ICON),
                pressed = color(c.stated(TOOLBAR.copy(states = setOf(PRESSED)), PRESSED)["overlay"], theme) ?: variable(theme, PRESS),
                onFill = if ("fill" in on) solid(on["fill"], theme, null) else fill,
                onIcon = color(on["icon-color"], theme) ?: variable(theme, ACCENT),
                sizes = ToolIconSizes.of(c, theme, scenes),
            )
        }

        private fun item(c: Cascade, theme: Theme, first: Boolean, selected: Boolean): CandidateLook {
            val states = setOfNotNull(FIRST.takeIf { first }, SELECTED.takeIf { selected })
            val target = Selector.Target(CANDIDATE.widget, states = states)
            val v = c.of(target)
            val chosen = if (selected) c.stated(target, SELECTED) else emptyMap()
            // a part's colour its own, else the candidate's as CSS inherits it, else theme 3.0's of that part
            fun part(name: String, otherwise: String): Argb {
                val p = target.copy(part = name)
                val set = if (selected) c.stated(p, SELECTED)["color"] ?: chosen["color"] else c.of(p)["color"]
                return color(set, theme) ?: variable(theme, if (selected) ACTIVE_TEXT else otherwise)
            }
            return CandidateLook(
                fill = if (selected) solid(chosen["fill"], theme, variable(theme, ACTIVE_BACKGROUND)) else solid(v["fill"], theme, null),
                pressed = color(c.stated(target.copy(states = states + PRESSED), PRESSED)["overlay"], theme) ?: variable(theme, PRESS),
                color = color(if (selected) chosen["color"] else v["color"], theme) ?: variable(theme, if (selected) ACTIVE_TEXT else TEXT),
                labelColor = part(LABEL, LABEL_COLOR),
                commentColor = part(COMMENT, COMMENT_COLOR),
                font = (v["font"] as? Value.Word)?.word,
                weight = (v["weight"] as? Value.Number)?.number?.toInt(),
            )
        }

        // a gradient or an image is none (warned of on reading)
        private fun base(v: Value?, theme: Theme): Base? = when (val f = (v as? Value.OfFill)?.fill) {
            is Fill.Solid -> theme.color(f.color).takeIf { !it.transparent }?.let(Base::Solid)
            is Fill.Picture -> Base.Picture(
                f.blurDp ?: theme.shownPicture?.blurDp ?: 0.0,
                f.brightness ?: theme.shownPicture?.brightness ?: FULL,
                f.over?.let(theme::color),
                variable(theme, BAR_COLOR),
            )
            else -> null
        }

        private fun solid(v: Value?, theme: Theme, otherwise: Argb?): Argb? {
            val f = (v as? Value.OfFill)?.fill ?: return otherwise
            return (f as? Fill.Solid)?.let { theme.color(it.color) }?.takeIf { !it.transparent }
        }

        private fun color(v: Value?, theme: Theme): Argb? = (v as? Value.OfColor)?.color?.let(theme::color)

        private fun variable(theme: Theme, name: String): Argb = theme.colors[name] ?: Argb.TRANSPARENT

        private const val CORNERS = 4
        private val SQUARE = Radius(List(CORNERS) { 0.0 })
        private val NO_INSET = Inset(0.0, 0.0, 0.0, 0.0)

        /** The block's shape on a bar whose candidates have none of their own. */
        val BLOCK_RADIUS = Radius(List(CORNERS) { 8.0 })
        val BLOCK_INSET = Inset(5.0, 1.0, 5.0, 1.0)
        private const val ACCENT_TINT = 0.28
        private const val TEXT_TINT = 0.14

        // the accent's tint seen against the bar (deep-blue's accent on its blue is not: 1.197)
        private const val SEEN = 1.2

        // the words on the block: WCAG's floor for large text, the candidates' size
        private const val READ = 3.0

        // each tint's alpha tried in turn, then lighter
        private val LIGHTER = listOf(1.0, 0.8, 0.6)
        private const val BYTE = 255.0
        private const val OPAQUE = 255
        private val WHITE = Argb.of(OPAQUE, OPAQUE, OPAQUE, OPAQUE)
        private val BLACK = Argb.of(OPAQUE, 0, 0, 0)
        private const val FLARE = 0.05
        private const val SRGB_KNEE = 0.04045
        private const val SRGB_SLOPE = 12.92
        private const val SRGB_OFFSET = 0.055
        private const val SRGB_GAMMA = 2.4
        private const val LUMA_R = 0.2126
        private const val LUMA_G = 0.7152
        private const val LUMA_B = 0.0722
        private const val FULL = 100.0
        private const val FIRST = "first"
        private const val SELECTED = "selected"
        private const val PRESSED = "pressed"
        private const val LABEL = "label"
        private const val COMMENT = "comment"
        private const val TEXT = "candidateText"
        private const val LABEL_COLOR = "candidateLabel"
        private const val COMMENT_COLOR = "candidateComment"
        private const val ACTIVE_TEXT = "genericActiveForeground"
        private const val ACTIVE_BACKGROUND = "genericActiveBackground"
        private const val PRESS = "keyPressHighlight"
        private const val DIVIDER_COLOR = "divider"
        private const val BAR_COLOR = "bar"
        private const val KEY_TEXT = "keyText"
        private const val TOOLBAR_ICON = "toolbarIcon"
        private const val ACCENT = "accentKey"
        private const val BACKGROUND = "background"
        private val PREEDIT = Selector.Target("preedit")
        private val TOOLBAR = Selector.Target("toolbar")
        private val CANDIDATE = Selector.Target("candidate")
        private val BAR = Selector.Target("bar")
        private val DIVIDER = Selector.Target("candidates-divider")
        private val PANEL = Selector.Target("candidates-panel")
        private val KEYBOARD = Selector.Target("keyboard")

        private val KEYBOARD_PANEL = Selector.Target("panel")
    }
}

/** [radius], [inset]: its block's own shape (首选加底色's), null: the bar's [BarLook.radius] and [BarLook.inset]. */
data class CandidateLook(
    val fill: Argb?,
    val pressed: Argb,
    val color: Argb,
    val labelColor: Argb,
    val commentColor: Argb,
    val font: String?,
    val weight: Int?,
    val radius: Radius? = null,
    val inset: Inset? = null,
)

/** [underline] null: the text's own (UnderlineSpan). */
data class PreeditLook(val color: Argb, val cursor: Argb, val underline: Underline?) {
    data class Underline(val widthDp: Double, val color: Argb?)
}

data class ToolbarLook(
    val fill: Argb?,
    val radius: Radius?,
    val icon: Argb,
    val pressed: Argb,
    val onFill: Argb?,
    val onIcon: Argb,
    val sizes: ToolIconSizes = ToolIconSizes(),
)

/** `height=` on `toolbar/[name]` in the scenes on, written under [scenes]. */
data class ToolIconRule(val name: String, val scenes: String, val percent: Double)

/**
 * How large the bar's icons are, % of the size the app draws each at: [all], and [rules] for the buttons set apart, the
 * winning one last. A button's own size is the engine's to say from them (RustBar.iconPercent), its two states alike.
 */
data class ToolIconSizes(val all: Double = FULL, val rules: List<ToolIconRule> = emptyList()) {
    companion object {
        private const val FULL = 100.0

        internal fun of(c: Cascade, theme: Theme, scenes: Set<String>): ToolIconSizes {
            val rules = theme.styles.flatMap { style ->
                val percent = (style.values["height"] as? Value.Percent)?.percent ?: return@flatMap emptyList()
                style.selectors.filter { it.tool in Icons.BAR && it.matches(Selector.Target("key", board = it.board, key = it.key), scenes) }
                    .map { Triple(it.specificity, style.order, ToolIconRule(it.tool!!, it.scenes.sorted().joinToString(" "), percent)) }
            }.sortedWith(compareBy({ it.first }, { it.second })).map { it.third }
            return ToolIconSizes((c.of(Selector.Target(Selector.TOOLBAR))["height"] as? Value.Percent)?.percent ?: FULL, rules)
        }
    }
}
