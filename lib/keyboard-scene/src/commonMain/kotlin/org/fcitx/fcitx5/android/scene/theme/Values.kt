/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

sealed interface Fill {
    data class Solid(val color: ColorExpr) : Fill

    data class Linear(val angle: Double, val stops: List<Pair<ColorExpr, Double>>) : Fill

    /** A nine-slice; [fallback] filled where the image is missing or not loaded yet. */
    data class Image(val file: String, val insets: List<Int>, val pxPerDp: Int, val fallback: ColorExpr? = null) : Fill

    /** null: as `<picture>` has it; [over] a colour laid over it, as theme 3.0 laid the key's colour. */
    data class Picture(val blurDp: Double?, val brightness: Double?, val over: ColorExpr? = null) : Fill
}

data class Radius(val corners: List<Double>, val half: Boolean = false)

data class Inset(val top: Double, val right: Double, val bottom: Double, val left: Double)

data class Shadow(val dx: Double, val dy: Double, val blur: Double, val color: ColorExpr?) {
    companion object {
        val NONE = Shadow(0.0, 0.0, 0.0, null)
    }
}

data class Border(val width: Double, val color: ColorExpr?) {
    companion object {
        val NONE = Border(0.0, null)
    }
}

data class Twin(val portrait: Double, val landscape: Double) {
    fun of(landscape: Boolean): Double = if (landscape) this.landscape else portrait
}

sealed interface Shown {
    data object ImeName : Shown
    data object None : Shown
    data class Text(val text: String) : Shown
    data class Icon(val name: String) : Shown
}

sealed interface Value {
    data class OfShown(val shown: Shown) : Value
    data class OfPath(val path: ShapePath) : Value

    data class Percent(val percent: Double) : Value
    data class OfFill(val fill: Fill) : Value
    data class OfColor(val color: ColorExpr) : Value
    data class OfRadius(val radius: Radius) : Value
    data class OfInset(val inset: Inset) : Value
    data class OfShadow(val shadow: Shadow) : Value
    data class OfBorder(val border: Border) : Value
    data class Word(val word: String) : Value
    data class Number(val number: Double) : Value
    data class Flag(val on: Boolean) : Value
    data class OfTwin(val twin: Twin) : Value
    data class OfTransition(val transition: Transition) : Value
    data class OfAppear(val appear: Appear) : Value
    data class OfEffect(val effect: Effect?) : Value
}

sealed interface Effect {
    val file: String
    val ms: Int

    data class Ripple(override val file: String, val radius: Double, override val ms: Int) : Effect

    data class Particles(override val file: String, val count: Int, val spread: Double, override val ms: Int) : Effect
}

data class Transition(val ms: Int, val easing: String)

data class Appear(val kind: String, val ms: Int)

object Values {
    /** `sticker="none"`: no sticker, over one a less specific style sets. */
    const val NONE = "none"

    const val RETURN_ICON = "return-icon-"

    val RETURN_ACTIONS = listOf("send", "search", "go", "next", "done", "newline")
}
