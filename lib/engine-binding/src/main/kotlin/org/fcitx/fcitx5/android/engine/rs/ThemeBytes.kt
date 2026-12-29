/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.scene.KeyState
import org.fcitx.fcitx5.android.scene.look.BarBase
import org.fcitx.fcitx5.android.scene.look.BoardBase
import org.fcitx.fcitx5.android.scene.look.Box
import org.fcitx.fcitx5.android.scene.look.Crop
import org.fcitx.fcitx5.android.scene.look.Gap
import org.fcitx.fcitx5.android.scene.look.Insets
import org.fcitx.fcitx5.android.scene.look.KeyFill
import org.fcitx.fcitx5.android.scene.look.KeyLabel
import org.fcitx.fcitx5.android.scene.look.KeyOverride
import org.fcitx.fcitx5.android.scene.look.KeyPressed
import org.fcitx.fcitx5.android.scene.look.Keys
import org.fcitx.fcitx5.android.scene.look.KindStyle
import org.fcitx.fcitx5.android.scene.look.NineSlice
import org.fcitx.fcitx5.android.scene.look.Palette
import org.fcitx.fcitx5.android.scene.look.PressEffect
import org.fcitx.fcitx5.android.scene.look.Text
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.pet.Pet
import org.fcitx.fcitx5.android.scene.pet.PetState
import org.fcitx.fcitx5.android.scene.theme.Appear
import org.fcitx.fcitx5.android.scene.theme.Argb
import org.fcitx.fcitx5.android.scene.theme.BlankKeys
import org.fcitx.fcitx5.android.scene.theme.Border
import org.fcitx.fcitx5.android.scene.theme.ColorExpr
import org.fcitx.fcitx5.android.scene.theme.Effect
import org.fcitx.fcitx5.android.scene.theme.Fill
import org.fcitx.fcitx5.android.scene.theme.Inset
import org.fcitx.fcitx5.android.scene.theme.KeySound
import org.fcitx.fcitx5.android.scene.theme.Meta
import org.fcitx.fcitx5.android.scene.theme.Picture
import org.fcitx.fcitx5.android.scene.theme.Radius
import org.fcitx.fcitx5.android.scene.theme.Selector
import org.fcitx.fcitx5.android.scene.theme.Shadow
import org.fcitx.fcitx5.android.scene.theme.ShapePath
import org.fcitx.fcitx5.android.scene.theme.Shown
import org.fcitx.fcitx5.android.scene.theme.Style
import org.fcitx.fcitx5.android.scene.theme.SvgSubset
import org.fcitx.fcitx5.android.scene.theme.SystemColors
import org.fcitx.fcitx5.android.scene.theme.Theme
import org.fcitx.fcitx5.android.scene.theme.Transition
import org.fcitx.fcitx5.android.scene.theme.Twin
import org.fcitx.fcitx5.android.scene.theme.Value
import org.fcitx.fcitx5.android.scene.look.Picture as LookPicture

// each in files_bytes.rs's order

/** [system] and [source]: those it was read with and from, which the answer leaves out. */
internal fun FileIn.theme(system: SystemColors, source: String): Theme = Theme(
    name = text(),
    dark = flag(),
    version = text(),
    colors = colors(),
    styles = list { Style(list(::selector), list { text() to value() }.toMap(), int(), int()) },
    fonts = textMap(),
    icons = textMap(),
    picture = opt(::picture),
    variants = listOf(false, true).filterTo(LinkedHashSet()) { flag() },
    baseColors = colors(),
    darkColors = opt(::colors),
    meta = opt { Meta(textOpt(), textOpt(), textOpt(), textOpt(), textOpt()) },
    systemColors = system,
    soundFiles = list { text() to text() },
    darkPicture = opt(::picture),
    tintedIcons = texts().toSet(),
    pet = opt(::pet),
    keySounds = list { KeySound(list(::selector), text()) },
    source = source,
)

private fun FileIn.colors(): Map<String, Argb> = list { text() to argb() }.toMap()

private fun FileIn.picture() = Picture(text(), number(), number(), textMap(), flag())

private fun FileIn.pet() = Pet(
    place = Pet.Place.entries[tag()],
    align = Pet.Align.entries[tag()],
    sizeDp = number(),
    offsetXDp = number(),
    offsetYDp = number(),
    states = list { PetState.Name.entries[tag()] to PetState(text(), int(), int(), int(), flag()) }.toMap(),
)

private fun FileIn.selector() = Selector(
    scenes = texts().toSet(),
    widget = text(),
    board = textOpt(),
    key = textOpt(),
    starRole = textOpt(),
    classes = texts().toSet(),
    roles = texts().toSet(),
    states = texts().toSet(),
    part = textOpt(),
)

private fun FileIn.color(): ColorExpr = when (val t = tag()) {
    0 -> ColorExpr.Literal(argb())
    1 -> ColorExpr.Ref(text())
    2 -> ColorExpr.Fn(text(), list(::color), number())
    3 -> ColorExpr.System(text(), color())
    else -> error("colour $t")
}

private fun FileIn.shadow() = Shadow(number(), number(), number(), opt(::color))

private fun FileIn.border() = Border(number(), opt(::color))

@Suppress("CyclomaticComplexMethod", "MagicNumber")
private fun FileIn.value(): Value = when (val t = tag()) {
    0 -> Value.OfShown(shown())
    1 -> Value.OfPath(ShapePath(segments()))
    2 -> Value.Percent(number())
    3 -> Value.OfFill(fill())
    4 -> Value.OfColor(color())
    5 -> Value.OfRadius(Radius(List(4) { number() }, flag()))
    6 -> Value.OfInset(Inset(number(), number(), number(), number()))
    7 -> Value.OfShadow(shadow())
    8 -> Value.OfBorder(border())
    9 -> Value.Word(text())
    10 -> Value.Number(number())
    11 -> Value.Flag(flag())
    12 -> Value.OfTwin(Twin(number(), number()))
    13 -> Value.OfTransition(Transition(int(), text()))
    14 -> int().let { ms -> Value.OfAppear(Appear(text(), ms)) }
    15 -> Value.OfEffect(opt(::effect))
    else -> error("value $t")
}

private fun FileIn.shown(): Shown = when (val t = tag()) {
    0 -> Shown.ImeName
    1 -> Shown.None
    2 -> Shown.Text(text())
    3 -> Shown.Icon(text())
    else -> error("content $t")
}

private fun FileIn.effect(): Effect {
    val ripple = tag() == 0
    val ms = int()
    val file = text()
    return if (ripple) Effect.Ripple(file, number(), ms) else Effect.Particles(file, int(), number(), ms)
}

private fun FileIn.fill(): Fill = when (val t = tag()) {
    0 -> Fill.Solid(color())
    1 -> Fill.Linear(number(), list { color() to number() })
    2 -> Fill.Image(text(), list(::int), int(), opt(::color))
    3 -> Fill.Picture(opt(::number), opt(::number), opt(::color))
    else -> error("fill $t")
}

private fun FileIn.segments(): List<ShapePath.Segment> = list {
    when (val t = tag()) {
        0 -> ShapePath.Segment.Move(number(), number())
        1 -> ShapePath.Segment.Line(number(), number())
        2 -> ShapePath.Segment.Quad(number(), number(), number(), number())
        3 -> ShapePath.Segment.Cubic(number(), number(), number(), number(), number(), number())
        4 -> ShapePath.Segment.Close
        else -> error("segment $t")
    }
}

internal fun FileIn.icon(): SvgSubset.Icon {
    // its paths are its third and come last
    val box = List(4) { number() }
    return SvgSubset.Icon(box[0], box[1], list { SvgSubset.Path(segments(), flag(), number(), opt(::argb)) }, box[2], box[3])
}

internal fun FileIn.blank() = BlankKeys.Blank(text(), text(), texts().toSet(), list { KeyState.entries[tag()] }.toSet())

internal fun FileIn.raised(): LookRaised = when (tag()) {
    0 -> LookRaised.Done(look(), flag())
    1 -> LookRaised.NotJson.also { texts() }
    2 -> LookRaised.UnknownVersion(texts().first())
    else -> LookRaised.Not(texts())
}

internal fun FileIn.look() = ThemeLookFile(
    name = units(),
    dark = flag(),
    look = ThemeLook(
        palette = palette(),
        picture = opt { LookPicture(units(), crop(), opt(::crop), int(), int()) },
        base = if (flag()) BoardBase.Picture else BoardBase.Color,
        bar = when (tag()) {
            0 -> BarBase.Transparent
            1 -> BarBase.Color
            else -> BarBase.Picture(int(), int())
        },
        keys = Keys(
            blocks = flag(),
            radiusDp = int(),
            borderDp = int(),
            shadowDp = int(),
            gap = Gap(int(), int(), int(), int()),
            press = PressEffect.entries[tag()],
            letter = kind(),
            function = kind(),
            space = kind(),
            enter = kind(),
            overrides = list { units() to KeyOverride(opt(::keyFill), opt(::pressed), KeyLabel.entries[tag()]) }.toMap(),
        ),
        text = Text(opt(::units), opt(::units), int(), int(), int()),
    ),
)

@Suppress("LongMethod")
private fun FileIn.palette() = Palette(
    int(), int(), int(), int(), int(), int(), int(), int(),
    int(), int(), int(), int(), int(), int(), int(), int(),
    int(), int(), int(), int(), int(), int(), int(), int(),
)

private fun FileIn.crop() = Crop(units(), opt { Box(int(), int(), int(), int()) }, int())

private fun FileIn.slice() = NineSlice(units(), Insets(int(), int(), int(), int()), int())

private fun FileIn.kind() = KindStyle(keyFill(), pressed())

private fun FileIn.keyFill(): KeyFill = when (tag()) {
    0 -> KeyFill.Color
    1 -> KeyFill.Image(slice())
    else -> KeyFill.Picture(int(), int())
}

private fun FileIn.pressed(): KeyPressed = when (tag()) {
    0 -> KeyPressed.Darken
    1 -> KeyPressed.Color(int())
    else -> KeyPressed.Image(slice())
}

internal fun FileOut.look(file: ThemeLookFile) {
    units(file.name)
    flag(file.dark)
    val look = file.look
    colors(look.palette)
    opt(look.picture) {
        require(!it.animated) { "an animated picture in a 3.0 theme" }
        units(it.src)
        crop(it.portrait)
        opt(it.landscape, ::crop)
        int(it.brightness)
        int(it.blurDp)
    }
    flag(look.base == BoardBase.Picture)
    when (val bar = look.bar) {
        BarBase.Transparent -> tag(0)
        BarBase.Color -> tag(1)
        is BarBase.Picture -> {
            tag(2)
            int(bar.blurDp)
            int(bar.brightness)
        }
    }
    keys(look.keys)
    val text = look.text
    opt(text.keyFont, ::units)
    opt(text.candidateFont, ::units)
    listOf(text.keyWeight, text.candidateWeight, text.keyScale).forEach(::int)
}

private fun FileOut.colors(p: Palette) = with(p) {
    listOf(
        backgroundColor, barColor, keyboardColor, keyBackgroundColor, keyTextColor, candidateTextColor, candidateLabelColor,
        candidateCommentColor, altKeyBackgroundColor, altKeyTextColor, accentKeyBackgroundColor, accentKeyTextColor,
        keyPressHighlightColor, keyShadowColor, popupBackgroundColor, popupTextColor, spaceBarColor, dividerColor,
        clipboardEntryColor, genericActiveBackgroundColor, genericActiveForegroundColor, keyBorderColor, keyHintColor, toolbarIconColor,
    ).forEach(::int)
}

private fun FileOut.keys(k: Keys) {
    flag(k.blocks)
    listOf(k.radiusDp, k.borderDp, k.shadowDp, k.gap.h, k.gap.v, k.gap.hLand, k.gap.vLand).forEach(::int)
    tag(k.press.ordinal)
    k.kinds().forEach {
        keyFill(it.fill)
        pressed(it.pressed)
    }
    list(k.overrides.entries) { (name, own) ->
        units(name)
        opt(own.fill, ::keyFill)
        opt(own.pressed, ::pressed)
        tag(own.label.ordinal)
    }
}

private fun FileOut.crop(c: Crop) {
    units(c.file)
    opt(c.cropRect) { listOf(it.left, it.top, it.right, it.bottom).forEach(::int) }
    int(c.rotation)
}

private fun FileOut.slice(s: NineSlice) {
    units(s.file)
    listOf(s.insets.left, s.insets.top, s.insets.right, s.insets.bottom, s.pxPerDp).forEach(::int)
}

private fun FileOut.keyFill(f: KeyFill) = when (f) {
    KeyFill.Color -> tag(0)
    is KeyFill.Image -> {
        tag(1)
        slice(f.slice)
    }
    is KeyFill.Picture -> {
        tag(2)
        int(f.blurDp)
        int(f.brightness)
    }
}

private fun FileOut.pressed(p: KeyPressed) = when (p) {
    KeyPressed.Darken -> tag(0)
    is KeyPressed.Color -> {
        tag(1)
        int(p.argb)
    }
    is KeyPressed.Image -> {
        tag(2)
        slice(p.slice)
    }
}
