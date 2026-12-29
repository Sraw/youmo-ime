/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.theme

import kotlin.math.roundToInt

/** A colour, `0xAARRGGBB` as Android has it (and theme 3.0 wrote it). */
data class Argb(val value: Int) {
    val alpha: Int get() = (value ushr ALPHA_SHIFT) and BYTE
    val red: Int get() = (value shr RED_SHIFT) and BYTE
    val green: Int get() = (value shr GREEN_SHIFT) and BYTE
    val blue: Int get() = value and BYTE

    val transparent: Boolean get() = alpha == 0

    /** `#aarrggbb`, as the scene's text writes it. */
    override fun toString(): String = "#" + (value.toLong() and ALL).toString(HEX).padStart(EIGHT, '0')

    companion object {
        val TRANSPARENT = Argb(0)

        fun of(a: Int, r: Int, g: Int, b: Int): Argb =
            Argb((a.channel() shl ALPHA_SHIFT) or (r.channel() shl RED_SHIFT) or (g.channel() shl GREEN_SHIFT) or b.channel())

        private fun Int.channel(): Int = coerceIn(0, BYTE)

        private const val ALPHA_SHIFT = 24
        private const val RED_SHIFT = 16
        private const val GREEN_SHIFT = 8
        private const val BYTE = 0xFF
        private const val ALL = 0xFFFFFFFFL
        private const val HEX = 16
        private const val EIGHT = 8
    }
}

/**
 * A colour as theme-4.xsd writes it, before its variables are known: `#rrggbb`, `#aarrggbb`,
 * `@name`, `transparent`, or a function of colours:
 * - `darker(c, n%)`: each of r, g, b n% nearer black; `lighter(c, n%)`: nearer white;
 * - `alpha(c, n%)`: c with its alpha set to n% (not multiplied: what the maker's slider shows);
 * - `mix(a, b, n%)`: n% of the way from a to b, alpha too (the floating handle's 10% of the text);
 * - `system(name, c)`: the system's colour [name] (Material's roles, Android's palette), c where the reader was given none (an older Android, the web).
 */
sealed interface ColorExpr {
    data class Literal(val argb: Argb) : ColorExpr
    data class Ref(val name: String) : ColorExpr
    data class Fn(val name: String, val args: List<ColorExpr>, val percent: Double) : ColorExpr
    data class System(val name: String, val fallback: ColorExpr) : ColorExpr

    /** Its colour, [vars] giving a variable's (null: no such colour), [system] the system's (null: the fallback). */
    fun resolve(vars: (String) -> Argb?, system: (String) -> Argb? = { null }): Argb? = when (this) {
        is Literal -> argb
        is Ref -> vars(name)
        is Fn -> args.map { it.resolve(vars, system) ?: return null }.let { apply(name, it, percent / PERCENT) }
        is System -> fallback.resolve(vars, system)?.let { system(name) ?: it }
    }

    companion object {
        private const val PERCENT = 100.0
        private const val FULL = 255
        private fun apply(name: String, c: List<Argb>, f: Double): Argb {
            val a = c[0]
            return when (name) {
                "darker" -> Argb.of(a.alpha, toward(a.red, 0, f), toward(a.green, 0, f), toward(a.blue, 0, f))
                "lighter" -> Argb.of(a.alpha, toward(a.red, FULL, f), toward(a.green, FULL, f), toward(a.blue, FULL, f))
                "alpha" -> Argb.of((FULL * f).roundToInt(), a.red, a.green, a.blue)
                else -> {
                    val b = c[1]
                    Argb.of(toward(a.alpha, b.alpha, f), toward(a.red, b.red, f), toward(a.green, b.green, f), toward(a.blue, b.blue, f))
                }
            }
        }

        private fun toward(from: Int, to: Int, f: Double): Int = (from + (to - from) * f).roundToInt()
    }
}
