/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.look

import kotlin.random.Random

/** Looks of any values, and what their texts are spoiled with: the same of the same [Random]. */
object RandomLooks {
    val names = listOf(
        "a", "", "  ", "主题", "a\"b\\c", "tab\there\nand\u000b\u000c\b\r", "<&>'\"", "😀".repeat(40), "x" + "😀".repeat(40),
        "\u3000\u00a0", "half \ud83d", "half \ude00 more", "\u0001\u007f\u0085\u2028\ufffe\uffff", "z".repeat(65), "#dark",
    )

    val files = listOf(
        "a.png", "/x/a.png", "/y/a.png", "/z/A.PNG", "a (1).png", "...", "", "/", ".png", "a.verylongextension",
        "a.tenletters", "b,c;d.png", "图 片.png", "n".repeat(130) + ".png", "n".repeat(130) + "/" + "m".repeat(130),
        "😀".repeat(63) + ".png", "x" + "😀".repeat(64), "\ud800.png", "\ud801.png", "?.png", "a~2.png", "tab\t.png",
        "a&b<.ttf", "font.ttf",
    )

    val keys = listOf(
        "qwerty/q", "qwerty/shift", "*/shift", "*/backspace", "qwerty/backspace", "*/enter", "nine/enter", "*/space",
        "qwerty/space", "*/comma", "qwerty/comma", "*/Shift", "*/,", "zhuyin/,", "number/.", "number/*",
        "qwerty/[a]:b*\\", "k20/r1c1", "a-b/c/d", "qwerty/" + "k".repeat(32), "qwerty/" + "k".repeat(33), "qwerty/\ud800",
        "qwerty/\ud801", "qwerty/?", "qwerty/<&>\"", "qwerty/字", "qwerty/😀", "*/lookup-on", "zhuyin-nine/1",
    )

    /** JSON texts: each kind of value, and numbers at the ends of the ranges. */
    val values = listOf(
        "null", "true", "false", "\"8\"", "\"\"", "\"color\"", "\"picture\"", "\"image\"", "\"3.0\"", "8", "8e0", "80e-1",
        "8.0", "8.5", "-0", "0", "-1", "1", "3", "4", "24", "25", "26", "100", "101", "90", "85", "131", "300", "9", "1024",
        "1025", "2147483647", "2147483648", "-2147483648", "-2147483649", "99999999999999999999", "1e400", "0e400", "01",
        "+1", "1.", ".5", "-", "NaN", "abc", "nul", "TRUE", "\"TRUE\"", "\"fal\u017fe\"", "\" 5\"", "\"5 \"",
        "\"\\\"5\\\"\"", "\"5e1\"", "\"-5e-1\"", "\"5e1-1\"", "\"-\"", "\"e1\"", "\"0x1\"", "\"９\"",
        "\"-9223372036854775808\"", "\"9223372036854775808\"", "[]", "[1,2,3]", "[1,2,3,4]", "[-1,2,3,4]", "[1,2,3,4,5]",
        "[1,\"2\",3,4]", "[1,2,3,4,]", "[0,0,2000,2147483647]", "{}", "{\"type\":\"color\"}", "{\"type\":\"darken\"}",
        "{\"type\":\"color\",\"argb\":5}", "{\"type\":\"picture\",\"blurDp\":0,\"brightness\":100}",
        "{\"type\":\"image\",\"file\":\"a.png\",\"insets\":[1,2,3,4],\"pxPerDp\":1}", "{\"type\":\"x\"}", "\"\\ud800\"",
        "\"\\ud83d\\ude00\"", "\"\\u12\"", "\"\\x\"", "\"a\nb\"",
    )

    /** [text] as a file may hold it: half of a surrogate pair only as an escape. */
    fun escapedHalves(text: String) = buildString {
        text.forEachIndexed { i, c ->
            val whole = c.isHighSurrogate() && text.getOrNull(i + 1)?.isLowSurrogate() == true ||
                c.isLowSurrogate() && text.getOrNull(i - 1)?.isHighSurrogate() == true
            if (c.isSurrogate() && !whole) append("\\u").append(c.code.toString(16)) else append(c)
        }
    }

    /** [text] cut short, or some letters of it gone, others or twice. */
    fun typo(text: String, r: Random): String {
        val at = r.nextInt(text.length)
        val put = "{}[]\",:\\ 0e-.x\n\u0000字".random(r).toString()
        return when (r.nextInt(5)) {
            0 -> text.take(at)
            1 -> text.removeRange(at, minOf(at + r.nextInt(1, 6), text.length))
            2 -> text.replaceRange(at, at + 1, put)
            3 -> text.take(at) + text.substring(r.nextInt(text.length))
            else -> text.substring(0, at) + put + text.substring(at)
        }
    }

    private fun colour(r: Random) =
        if (r.nextInt(10) == 0) listOf(0, -1, Int.MIN_VALUE, Int.MAX_VALUE, 255).random(r) else r.nextInt()

    private fun slice(r: Random): NineSlice {
        val edge = { if (r.nextInt(20) == 0) 5000 else r.nextInt(1100) }
        return NineSlice(files.random(r), Insets(edge(), edge(), edge(), edge()), r.nextInt(1, 9))
    }

    private fun fill(r: Random, picture: Boolean): KeyFill = when (r.nextInt(if (picture) 3 else 2)) {
        0 -> KeyFill.Color
        1 -> KeyFill.Image(slice(r))
        else -> KeyFill.Picture(r.nextInt(26), r.nextInt(101))
    }

    private fun pressed(r: Random): KeyPressed = when (r.nextInt(4)) {
        0 -> KeyPressed.Image(slice(r))
        1 -> KeyPressed.Color(colour(r))
        else -> KeyPressed.Darken
    }

    private fun picture(r: Random): Picture {
        val crop = { Crop(files.random(r), if (r.nextBoolean()) Box(colour(r), 2, -3, 4) else null, r.nextInt(4) * 90) }
        return Picture(files.random(r), crop(), if (r.nextBoolean()) crop() else null, r.nextInt(101), r.nextInt(26))
    }

    private fun keys(r: Random, picture: Boolean): Keys {
        // a few faces, so that single keys share one
        val fills = List(3) { fill(r, picture) }
        val presses = List(3) { pressed(r) }
        val single = {
            KeyOverride(
                fills.random(r).takeIf { r.nextInt(3) > 0 }, presses.random(r).takeIf { r.nextInt(3) > 0 },
                KeyLabel.entries.random(r),
            )
        }
        val kind = {
            if (r.nextInt(3) == 0) KindStyle(KeyFill.Color, KeyPressed.Darken) else KindStyle(fill(r, picture), pressed(r))
        }
        return Keys(
            r.nextBoolean(), if (r.nextInt(5) == 0) 0 else r.nextInt(25), r.nextInt(4), r.nextInt(4),
            Gap(r.nextInt(25), r.nextInt(25), r.nextInt(25), r.nextInt(25)),
            PressEffect.entries.random(r), kind(), kind(), kind(), kind(),
            keys.shuffled(r).take(listOf(0, 0, 1, 2, 5, 12, keys.size).random(r)).associateWith { single() },
        )
    }

    fun look(r: Random): ThemeLook {
        val picture = if (r.nextBoolean()) picture(r) else null
        val has = picture != null
        val c = List(24) { colour(r) }
        return ThemeLook(
            Palette(
                c[0], c[1], c[2], c[3], c[4], c[5], c[6], c[7], c[8], c[9], c[10], c[11],
                c[12], c[13], c[14], c[15], c[16], c[17], c[18], c[19], c[20], c[21], c[22], c[23],
            ),
            picture,
            if (has && r.nextInt(3) > 0) BoardBase.Picture else BoardBase.Color,
            if (has && r.nextBoolean()) {
                BarBase.Picture(r.nextInt(26), r.nextInt(101))
            } else {
                listOf(BarBase.Color, BarBase.Transparent).random(r)
            },
            keys(r, has),
            Text(
                files.random(r).takeIf { r.nextBoolean() }, files.random(r).takeIf { r.nextBoolean() },
                Text.WEIGHTS.random(r), Text.WEIGHTS.random(r), r.nextInt(85, 131),
            ),
        )
    }
}
