/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

import org.fcitx.fcitx5.android.scene.ThemeText.materialLight
import org.fcitx.fcitx5.android.scene.ThemeText.theme
import org.fcitx.fcitx5.android.scene.engine.BarLook
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.Cascade
import org.fcitx.fcitx5.android.scene.theme.Cascades
import org.fcitx.fcitx5.android.scene.theme.ColorExpr
import org.fcitx.fcitx5.android.scene.theme.Fill
import org.fcitx.fcitx5.android.scene.theme.Inset
import org.fcitx.fcitx5.android.scene.theme.KeyLook
import org.fcitx.fcitx5.android.scene.theme.Selector
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.fcitx.fcitx5.android.scene.theme.Twin
import org.fcitx.fcitx5.android.scene.theme.Value
import org.fcitx.fcitx5.android.scene.theme.Values
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertTrue

/** A theme as Rust reads it: its cascade, its two versions, its files' paths, which the app's own views take. */
class ThemeReadTest {
    @Test
    fun cascadeKindRoleNameAndScenes() {
        val t = theme("<style select=\"*/enter\" fill=\"#ff0000\"/>", "<style select=\"qwerty/enter\" radius=\"9dp\"/>")
        val c = Cascade(t, emptySet())
        val enter = Selector.Target("key", "qwerty", "enter", "enter", setOf("enter"))
        val look = KeyLook(c.of(enter), t)
        assertEquals(Fill.Solid(ColorExpr.Literal(Argb(0xFFFF0000.toInt()))), look.fill, "*/enter over key.enter")
        assertEquals(9.0, look.radius.corners.first(), "a name given only a radius keeps the rest")
        assertEquals(Argb(0x1F000000), KeyLook(c.of(enter.copy(states = setOf("pressed"))), t).overlay)
        assertEquals(Inset(4.0, 3.0, 4.0, 3.0), KeyLook(Cascade(t, setOf("landscape")).of(enter), t).inset)
        // a part takes the key's own where it sets none
        assertEquals(Value.OfColor(ColorExpr.Ref("keyHint")), c.of(Selector.Target("key", "qwerty", "q", null, setOf("letter"), part = "mark"))["color"])
    }

    @Test
    fun aSlotIsNoneOfItsBoardsEveryKey() {
        val t = theme("<style select=\"handwriting/*\" fill=\"#ff0000\"/>", "<style select=\"handwriting/pad, key.letter\" radius=\"9dp\"/>")
        val pad = Selector.Target("key", "handwriting", "pad", null, setOf("letter"), slot = true)
        assertEquals(listOf(false, true, true), t.styles.takeLast(2).flatMap { it.selectors }.map { it.matches(pad, emptySet()) })
    }

    // Cascade.of caches a key no selector names as any key: what it gives must be what a cascade caching nothing would
    @Test
    fun keptLooksAreEachKeysOwn() {
        val t = theme(
            "<style select=\"qwerty/q\" fill=\"#00ff00\"/>",
            "<style select=\"@flat qwerty/w\" radius=\"7dp\"/>",
            "<style select=\"qwerty/e label\" color=\"#123456\"/>",
        )
        fun key(name: String, part: String? = null) = Selector.Target("key", "qwerty", name, null, setOf("letter"), emptySet(), part)
        val asked = listOf(key("a"), key("q"), key("w"), key("e"), key("a", "label"), key("e", "label"), key("q", "label"), key("w", "mark"))
        for (scene in listOf(emptySet(), setOf("flat"))) {
            val c = Cascade(t, scene)
            val one = asked.associateWith { c.of(it) }
            val other = Cascade(t, scene).let { o -> asked.reversed().associateWith { o.of(it) } }
            for (k in asked) {
                val fresh = Cascade(t, scene).of(k)
                assertEquals(fresh, one[k], "$k in $scene")
                assertEquals(fresh, other[k], "$k in $scene, the other order")
            }
            assertEquals(Fill.Solid(ColorExpr.Literal(Argb(0xFF00FF00.toInt()))), KeyLook(c.of(key("q")), t).fill)
            assertEquals(KeyLook(c.of(key("a")), t).fill, KeyLook(c.of(key("r")), t).fill)
            val wRadius = KeyLook(c.of(key("w")), t).radius.corners.first()
            if ("flat" in scene) assertEquals(7.0, wRadius) else assertEquals(KeyLook(c.of(key("a")), t).radius, KeyLook(c.of(key("w")), t).radius)
        }
    }

    private fun both(text: String): Theme = ThemeText.read(text.replace("dark=\"false\"", "variants=\"light dark\""))

    @Test
    fun aDarkVersionHasTheLightOnesColoursButItsOwn() {
        val dark = "</colors>\n<colors variant=\"dark\"><color name=\"key\" value=\"#101010\"/></colors>"
        val t = both(ThemeText.materialLightSource.replace("</colors>", dark))
        assertEquals(setOf(false, true), t.variants)
        assertEquals(materialLight.colors, t.colors, "the light version is drawn until one is picked")
        val drawn = t.variant(dark = true)
        assertEquals(true, drawn.dark)
        assertEquals(Argb(0xFF101010.toInt()), drawn.colors["key"])
        assertEquals(materialLight.colors["keyText"], drawn.colors["keyText"], "not given: the light one's")
        assertEquals(t.colors, drawn.variant(dark = false).colors)
        assertTrue(materialLight.variant(dark = true) === materialLight, "only the one it has")
    }

    private val light = "<picture src=\"bg.png\" brightness=\"100%\" blur=\"0\"><cut orientation=\"portrait\" file=\"bg-p.png\"/></picture>"
    private val dark = "<picture variant=\"dark\" src=\"bg-dark.png\" brightness=\"60%\" blur=\"0\"><cut orientation=\"portrait\" file=\"bg-dark-p.png\"/></picture>"

    private fun pictured(vararg style: String) = both(ThemeText.withStyle(*style).replace("</colors>", "</colors>\n$light\n$dark"))

    @Test
    fun eachVersionDrawsItsOwnPicture() {
        val t = pictured("<style select=\"bar\" fill=\"picture\"/>")
        for ((version, picture) in mapOf(false to ("bg.png" to 100.0), true to ("bg-dark.png" to 60.0))) {
            val v = t.variant(version)
            assertEquals(picture.first, v.shownPicture?.src)
            assertEquals(picture.second, (BarLook.of(Cascades(v), emptySet()).base as BarLook.Base.Picture).brightness)
        }
    }

    @Test
    fun everyFileItDrawsIsAtItsPath() {
        val t = pictured(
            "<style select=\"qwerty/q\" sticker=\"q.png\" fill=\"image(k.png, 1 1 1 1)\" effect=\"ripple-image(r.webp, 80%, 300ms)\"/>",
            "<style select=\"qwerty/w\" sticker=\"none\" effect=\"particles(p.webp, 3, 20dp, 300ms)\"/>",
            "<icon name=\"shift\" src=\"s.png\" tint=\"true\"/>",
        )
        val at = t.withPaths { "/p/$it" }
        assertEquals("/p/bg.png" to "/p/bg-dark-p.png", at.picture?.src to at.darkPicture?.cuts?.get("portrait"))
        assertEquals("/p/s.png", at.icons["shift"])
        assertEquals(setOf("shift"), at.tintedIcons)
        val (q, w) = at.styles.takeLast(2).map { it.values }
        assertEquals(Value.Word("/p/q.png"), q["sticker"])
        assertEquals("/p/k.png", ((q["fill"] as Value.OfFill).fill as Fill.Image).file)
        assertEquals("/p/r.webp", (q["effect"] as Value.OfEffect).effect?.file)
        assertEquals("/p/p.webp", (w["effect"] as Value.OfEffect).effect?.file)
        assertEquals(Value.Word(Values.NONE), w["sticker"])
        assertEquals(t.variants, at.variants)
    }

    @Test
    fun theKeyboardsSizesAreTheLastStyles() {
        val t = theme("<style select=\"keyboard\" height=\"40% 50%\"/>", "<style select=\"keyboard\" height=\"45% 60%\" side-padding=\"4dp\"/>")
        assertEquals(Twin(45.0, 60.0), t.keyboardSizes.height)
        assertEquals(Twin(4.0, 4.0), t.keyboardSizes.sidePadding)
        assertEquals(null, t.keyboardSizes.bottomPadding)
        assertEquals(listOf(45.0, 60.0), listOf(false, true).map { t.keyboardSizes.height?.of(it) })
    }
}
