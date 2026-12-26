/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.skin

/**
 * A skin made in Sogou's own skin maker (搜狗自制皮肤): `phoneTheme.ini` (name, author, preview) and for each screen
 * width `<width>/skin.ini`: `[KeyboardBg] pic` under the bar and the keys, a key face `key_name` with
 * `layout_horizontal`/`layout_vertical` (a mode, then the two edges a stretch keeps), `text_color`, `_Press` its
 * pressed look, the bar's colours, and in some a picture drawn on a key (`fore_name`, `fore_char_name` a letter's).
 * It has no places for the keys: the app's layouts.
 */
internal class SogouDiySkin(private val f: SkinFiles) : SkinSource {
    private val res = f.names.mapNotNull { SKIN_AT.matchEntire(it)?.groupValues?.get(1) }.maxByOrNull { it.toIntOrNull() ?: 0 }
        ?: throw SkinError(SkinError.Reason.NO_KEYBOARD)
    private val skin = f.ini("$res/skin.ini")
    private val general = f.ini("phoneTheme.ini")["General"].orEmpty()
    override val name: String = general["skin_name"].orEmpty()
    override val author: String = general["skin_author"].orEmpty()
    override val preview: ByteArray? = SogouSkin.preview(f, general)
    override val variants: Set<Variant> = setOf(Variant.LIGHT)

    override fun look(variant: Variant): SkinLook {
        val look = SkinLook(SogouSkin.width(res))
        val background = skin["KeyboardBg"].orEmpty()
        val bar = skin["CandidateBar"].orEmpty()
        val picture = picture(background["pic"])
        look.boardColor = SkinText.color(background["color"])
        if (picture != null) SogouSkin.under(look, SkinFill.Image(picture, null), picture(bar["pic"])?.let { SkinFill.Image(it, insets(bar, it)) })
        look.barColor = look.barColor ?: look.boardColor
        look.candidate = SkinText.color(bar["text_color"])
        look.first = SkinText.color(bar["textfirst_color"])
        look.preedit = SkinText.color(skin["PinYin"]?.get("text_color"))
        look.hintText = SkinText.color(skin["Popup_Image"]?.get("text_color"))
        keys(look)
        letters(look)
        if ("KeyPress_Physics" in skin || "paster.ini" in f || f.names.any { it.endsWith("/paster.ini") }) look.notes += SkinNote.ANIMATION
        if (skin.values.any { "title_size" in it }) look.notes += SkinNote.TEXT_SIZE
        if (f.imageFailed) look.notes += SkinNote.IMAGES
        return look
    }

    private fun keys(look: SkinLook) {
        for ((selector, sections) in KINDS) {
            sections.firstOrNull { "key_name" in skin[it].orEmpty() }?.let { key(look, selector, it) }
        }
        val key = look.keys["key"] ?: throw SkinError(SkinError.Reason.NO_KEYBOARD)
        look.inset = SogouSkin.inset(look, key)
    }

    private fun key(look: SkinLook, selector: String, section: String) {
        val pressed = PRESSED.map { skin[section.removeSuffix("_Normal") + it] }.firstOrNull { it != null }.orEmpty()
        val s = skin.getValue(section)
        val fill = face(s) ?: return
        val kind = if (selector == "key") s else skin["Key26Function_Normal"].orEmpty()
        val color = listOf(s["text_color"], s["title_color"], s["maskcolor"], kind["text_color"]).firstNotNullOfOrNull(SkinText::color)
        val over = listOf(pressed["text_color"], pressed["title_color"]).firstNotNullOfOrNull(SkinText::color)
        // a picture of its own on the key, none of the app's; an empty one: the symbol is in the face
        val fore = s["fore_name"]?.let(::picture)
        val empty = fore != null && fore.opaqueBounds() == null
        if (fore != null && !empty) ICONS[selector]?.let { look.icon(it, fore, pressed["fore_name"]?.let(::picture)) }
        look.keys[selector] = SkinKey(fill, face(pressed), color, over, icons = selector != "key", drawn = empty && s["title_name_hide"]?.trim() == "1")
    }

    private fun letters(look: SkinLook) {
        for (c in 'A'..'Z') {
            val normal = picture(skin["Key26_$c"]?.get("fore_char_name"))?.takeIf { it.opaqueBounds() != null } ?: continue
            look.letterImage(c, normal, picture(skin["Key26_${c}_Press"]?.get("fore_char_name")))
        }
    }

    // a file named and not there is said
    private fun picture(name: String?): Pixels? {
        val n = name?.trim()?.takeIf { it.isNotEmpty() } ?: return null
        return f.face(f.first("$res/$n", n) ?: null.also { f.missing() })
    }

    private fun face(section: Map<String, String>): SkinFill? {
        val px = picture(section["key_name"]) ?: return null
        return if (px.opaqueBounds() == null) SogouSkin.CLEAR else SkinFill.Image(px, insets(section, px))
    }

    private fun insets(section: Map<String, String>, px: Pixels): Pixels.Box? {
        val across = edges(section["layout_horizontal"], px.width) ?: return null
        val down = edges(section["layout_vertical"], px.height) ?: return null
        return Pixels.Box(across.first, down.first, across.second, down.second)
    }

    // 'mode,first,last'; none where the two leave nothing to stretch
    private fun edges(value: String?, side: Int): Pair<Int, Int>? =
        SkinText.ints(value, EDGES)?.let { (_, a, b) -> (a to b).takeIf { a >= 0 && b >= 0 && a.toLong() + b < side } }

    companion object {
        private val SKIN_AT = Regex("(\\d+)/skin\\.ini")
        private const val EDGES = 3
        private val PRESSED = listOf("_Press", "Press")
        private val KINDS = listOf(
            "key" to listOf("Key26_Normal", "Key9_Normal"),
            "key.function" to listOf("Key26Function_Normal", "Key9Function_Normal"),
            "key.space" to listOf("Key26Function_space", "Key26_Space"),
            "key.enter" to listOf("Key26Function_return"),
            "key[role=backspace]" to listOf("Key26Function_del"),
            "key[role=shift]" to listOf("Key26Function_shift"),
            "key[role=lang]" to listOf("Key26Function_globe", "Key26Function_Normal"),
            "key[role=symbols]" to listOf("Key26Function_symbol"),
            "key[role=numbers]" to listOf("Key26Function_123"),
            "key[role=comma]" to listOf("Key26_PyDot"),
            "key[role=period]" to listOf("Key26_PyDot"),
        )
        private val ICONS = mapOf("key[role=backspace]" to "backspace", "key.enter" to "enter", "key[role=lang]" to "language", "key[role=numbers]" to "number-pad")

        /** Whether [names] are such a skin's: no `phoneSkin.ini`, which is a skin of the phone's own format. */
        fun accepts(names: Set<String>): Boolean =
            "phoneTheme.ini" in names && names.any(SKIN_AT::matches) && names.none { it.endsWith("phoneSkin.ini") }
    }
}
