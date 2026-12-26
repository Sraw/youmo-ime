/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

/**
 * An iFlytek (讯飞) skin made by hand from its published template (《皮肤制作规范》; a `.it` too): `info.ini` (name,
 * author, `Preview_Image`) and `<width>/style.ini`, `<width>/image.ini`, `<width>/res/`. Styles are numbered, a key's
 * own as `[<key>,<style>]`: `NM_`, `PS_` `Image` (`[Image<n>]`: `SRC`, `Scale` the band stretched, left, top, right,
 * bottom) or `Color`. It places no keys: the app's layouts.
 */
internal class XunfeiOwnSkin(private val f: SkinFiles) : SkinSource {
    private val size = sizes(f.names).let { s -> s.filter { it <= WIDTH }.maxOrNull() ?: s.minOrNull() }
        ?: throw SkinError(SkinError.Reason.NO_KEYBOARD)
    private val dir = "$size/"
    private val style = f.ini(dir + STYLE)
    private val image = f.ini(dir + IMAGE)
    private val info = f.ini(INFO)["THEME_INFO"].orEmpty()
    override val name: String = info["NAME"].orEmpty()
    override val author: String = info["AUTHOR"].orEmpty()
    override val preview: ByteArray? = info["Preview_Image"]?.trim()?.takeIf { it.isNotEmpty() }?.let { f.first(dir + "res/" + it, dir + it, it) }?.let(f::bytes)
    override val variants: Set<Variant> = setOf(Variant.LIGHT)

    private fun picture(number: String?): SkinFill.Image? {
        val s = image["Image" + (number?.trim() ?: return null)] ?: return null
        val px = f.face(s["SRC"]?.trim()?.takeIf { it.isNotEmpty() }?.let { f.first(dir + "res/" + it) ?: null.also { f.missing() } }) ?: return null
        val band = SkinText.ints(s["Scale"], SIDES)?.let { Pixels.Box(it[0], it[1], it[2], it.last()) }
            ?.takeIf { it.left in 0 until it.right && it.right <= px.width && it.top in 0 until it.bottom && it.bottom <= px.height }
        return SkinFill.Image(px, band?.let { Pixels.Box(it.left, it.top, px.width - it.right, px.height - it.bottom) })
    }

    // [style] of the key numbered [key], else of every key
    private fun of(style: Int, key: Int? = null) = this.style["$key,$style"] ?: this.style["$style"].orEmpty()

    private fun fill(s: Map<String, String>, state: String): SkinFill? {
        val img = picture(s[state + "Image"]) ?: return SkinText.color(s[state + "Color"])?.let { SkinFill.Color(it) }
        return if (img.pixels.opaqueBounds() == null) SkinFill.Color(0) else img
    }

    private fun color(s: Map<String, String>, state: String) = SkinText.color(s[state + "Color"])

    override fun look(variant: Variant): SkinLook {
        val look = SkinLook(size.coerceIn(MIN_WIDTH, MAX_WIDTH))
        SkinPatch.board(look, picture("26") ?: picture("1"), fill(of(BAR), NORMAL))
        val letter = SkinKey(fill(of(FACE, KEY_Q), NORMAL), fill(of(FACE, KEY_Q), PRESSED), color(of(LETTER), NORMAL), color(of(LETTER), PRESSED), icons = false)
        if (letter.fill == null) throw SkinError(SkinError.Reason.NO_KEYBOARD)
        look.keys["key"] = letter
        val function = of(FUNCTION_FACE)
        look.keys["key.function"] = SkinKey(fill(function, NORMAL) ?: letter.fill, fill(function, PRESSED) ?: letter.pressed, color(of(FUNCTION), NORMAL), color(of(FUNCTION), PRESSED), icons = true)
        for ((selector, key) in KEYS) {
            val own = (style["$key,$FUNCTION_FACE"] ?: style["$key,$FACE"]).orEmpty()
            val face = fill(own, NORMAL)?.takeUnless { SkinPatch.same(it, look.keys["key.function"]?.fill) } ?: continue
            look.keys[selector] = SkinKey(face, fill(own, PRESSED), color(of(FUNCTION, key), NORMAL), color(of(FUNCTION, key), PRESSED), icons = true)
        }
        for ((name, number) in ICONS) picture("${number}0")?.let { look.icon(name, it.pixels, picture("${number}1")?.pixels) }
        look.candidate = color(of(CANDIDATE), NORMAL)
        look.first = color(of(CANDIDATE), "FS_")
        look.hintFill = fill(of(BALLOON), NORMAL)
        font(look)
        look.notes += SkinNote.NO_DARK
        if (f.imageFailed) look.notes += SkinNote.IMAGES
        return look
    }

    private fun font(look: SkinLook) {
        val name = of(LETTER)["Font"]?.trim()?.takeIf { it.isNotEmpty() } ?: return
        val at = f.first(name, dir + name, dir + "res/" + name)
        val bytes = at?.let(f::bytes)
        if (bytes == null || bytes.size > SkinLimits.MAX_FONT_BYTES) look.notes += SkinNote.FONT else look.font = name.substringAfterLast('/').lowercase() to bytes
    }

    companion object {
        private const val INFO = "info.ini"
        private const val STYLE = "style.ini"
        private const val IMAGE = "image.ini"
        private const val NORMAL = "NM_"
        private const val PRESSED = "PS_"
        private const val SIDES = 4
        private const val WIDTH = 1080
        private const val MIN_WIDTH = 240
        private const val MAX_WIDTH = 4096
        private const val BAR = 302
        private const val FUNCTION_FACE = 601
        private const val FUNCTION = 602
        private const val FACE = 604
        private const val LETTER = 606
        private const val CANDIDATE = 614
        private const val BALLOON = 638
        private const val KEY_Q = 1125
        private val KEYS = listOf(
            "key.space" to 1112, "key.enter" to 1119, "key[role=backspace]" to 1115, "key[role=shift]" to 1158, "key[role=lang]" to 1113,
            "key[role=symbols]" to 1110, "key[role=numbers]" to 1118, "key[role=comma]" to 1111, "key[role=period]" to 1114,
        )
        private val ICONS = listOf(
            "backspace" to 1115, "enter" to 1119, "language" to 1113, "number-pad" to 1118, "shift" to 1158, "shift-once" to 1159, "shift-locked" to 1160,
        )
        private val SIZE = Regex("([1-9]\\d{0,4})/style\\.ini")

        private fun sizes(names: Set<String>): List<Int> =
            names.mapNotNull { n -> SIZE.matchEntire(n)?.groupValues?.get(1)?.takeIf { "$it/$IMAGE" in names }?.toInt() }

        fun accepts(names: Set<String>): Boolean = INFO in names && sizes(names).isNotEmpty()
    }
}
