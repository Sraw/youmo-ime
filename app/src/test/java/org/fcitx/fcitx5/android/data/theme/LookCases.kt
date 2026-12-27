/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.theme

import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonArray
import kotlinx.serialization.json.JsonElement
import kotlinx.serialization.json.JsonNull
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.jsonObject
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
import org.fcitx.fcitx5.android.scene.look.LookDefaults
import org.fcitx.fcitx5.android.scene.look.NineSlice
import org.fcitx.fcitx5.android.scene.look.Palette
import org.fcitx.fcitx5.android.scene.look.Picture
import org.fcitx.fcitx5.android.scene.look.PressEffect
import org.fcitx.fcitx5.android.scene.look.Text
import org.fcitx.fcitx5.android.scene.look.ThemeLook
import org.fcitx.fcitx5.android.scene.look.ThemeLookFile
import org.fcitx.fcitx5.android.scene.look.ThemeLookWriter
import kotlin.random.Random

/** Themes 3.0 and older made up for [LookParityTest]: whole ones, and spoiled ones as a file from anywhere may be. */
object LookCases {

    private val colours = Palette(1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12, 13, 14, 15, 16, 17, 18, 19, 20, 21)
    private val plain = ThemeLookWriter.write(ThemeLookFile("plain", false, LookDefaults.look(colours)))
    private const val NO_KEYS = "\"overrides\":{}"
    private const val HIDDEN = """{"fill":null,"pressed":null,"label":"hide"}"""

    private val names = listOf(
        "a", "", "  ", "主题", "a\"b\\c", "tab\there\nand\u000b\u000c\b\r", "<&>'\"", "😀".repeat(40), "x" + "😀".repeat(40),
        "\u3000\u00a0", "half \ud83d", "half \ude00 more", "\u0001\u007f\u0085\u2028\ufffe\uffff", "z".repeat(65), "#dark",
    )
    private val files = listOf(
        "a.png", "/x/a.png", "/y/a.png", "/z/A.PNG", "a (1).png", "...", "", "/", ".png", "a.verylongextension",
        "a.tenletters", "b,c;d.png", "图 片.png", "n".repeat(130) + ".png", "n".repeat(130) + "/" + "m".repeat(130),
        "😀".repeat(63) + ".png", "x" + "😀".repeat(64), "\ud800.png", "\ud801.png", "?.png", "a~2.png", "tab\t.png",
        "a&b<.ttf", "font.ttf",
    )
    private val keys = listOf(
        "qwerty/q", "qwerty/shift", "*/shift", "*/backspace", "qwerty/backspace", "*/enter", "nine/enter", "*/space",
        "qwerty/space", "*/comma", "qwerty/comma", "*/Shift", "*/,", "zhuyin/,", "number/.", "number/*",
        "qwerty/[a]:b*\\", "k20/r1c1", "a-b/c/d", "qwerty/" + "k".repeat(32), "qwerty/" + "k".repeat(33), "qwerty/\ud800",
        "qwerty/\ud801", "qwerty/?", "qwerty/<&>\"", "qwerty/字", "qwerty/😀", "*/lookup-on", "zhuyin-nine/1",
    )
    private val badKeys = listOf(
        "", "/a", "qwerty/", "Qwerty/q", "qwerty", "qwerty/a b", "qwerty/\u3000", "q-/a", "-/a", "**/a", "\ud800/a",
    )

    // JSON texts: each kind of value, and numbers at the ends of the ranges
    private val values = listOf(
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

    private fun nested(depth: Int) = "[".repeat(depth) + "]".repeat(depth)

    private fun nestedNames(depth: Int) = "{\"a\":".repeat(depth) + "1" + "}".repeat(depth)

    private fun with(text: String, member: String) = text.replaceFirst("{", "{$member,")

    private fun keyed(vararg names: String) =
        plain.replace(NO_KEYS, names.joinToString(",", "\"overrides\":{", "}") { "\"$it\":$HIDDEN" })

    private fun singles(n: Int) = keyed(*Array(n) { "qwerty/$it" })

    fun edges(): List<String> {
        val old = older(Random(1), "2.1")
        val texts = listOf(
            "", " ", "{", "{}", "[]", "null", "3", "\"3.0\"", "\uFEFF$plain", "\uFEFF\uFEFF$plain", "$plain x", "$plain\n",
            "$plain}", "$old x", "{\"version\":\"4.0\"} x", "{} x", "{\"version\":3.0}", "{\"version\":null}",
            "{\"version\":[]}", "{\"version\":\"\\ud800\"}", "{,}", "{\"a\":1,}", "{\"a\" 1}", "{a:1}", "{\"a\":1 \"b\":2}",
            "{\"a\":\u0001}", "\u0001", "\ud83d\ude00", nested(5000), "[".repeat(5000), nestedNames(5000),
        )
        val members = listOf(
            "\"version\":\"3.0\"", "\"version\":\"2.1\"", "\"name\":\"first\"", "\"\\u006eame\":\"first\"",
            "\"x\":\"${"a".repeat(4096)}\"", "\"x\":\"${"a".repeat(4097)}\"", "\"x\":${nested(31)}", "\"x\":${nested(32)}",
        )
        val deep = listOf(nested(398), nested(399), nested(400), nestedNames(398), nestedNames(399), nestedNames(400))
        val lengths = listOf("n".repeat(4096), "n".repeat(4097), "n".repeat(4095) + "\\n", "n".repeat(4096) + "\\n")
        return texts + members.map { with(plain, it) } + deep.map { with(old, "\"x\":$it") } +
            lengths.flatMap { n -> listOf(plain.replace("plain", n), with(old, "\"name\":\"$n\""), named(old, n)) } +
            listOf(
                plain.replace("\"3.0\"", "3.0"), singles(400), singles(401),
                keyed("qwerty/\\ud800", "qwerty/\\ud801"), keyed("qwerty/\\ud800", "qwerty/\\ud801", "qwerty/\\ud800"),
                plain.replace(",", " ,\r\n\t").replace(":", " : "),
            ) + limits() + loose(old) + shared()
    }

    /** Too long for the repo: a name whose length in 3.0 hangs on how it is escaped there. */
    fun long(): String = named(older(Random(1), "2.1"), "\\n".repeat(170_000))

    private fun put(text: String, member: String, value: Any) =
        Regex("\"$member\":(\"[^\"]*\"|[^,}]*)").replaceFirst(text, Regex.escapeReplacement("\"$member\":$value"))

    private fun named(text: String, name: String) = put(text, "name", "\"$name\"")

    private val ranges = mapOf(
        "pxPerDp" to 1..8, "vLand" to 0..24, "radiusDp" to 0..24, "borderDp" to 0..3, "shadowDp" to 0..3,
        "keyScale" to 85..130, "blurDp" to 0..25, "brightness" to 0..100,
    )

    /** Every number at its least and at its most, then each alone one past either end. */
    private fun limits(): List<String> {
        val look = LookDefaults.look(colours, Picture("s.png", Crop("c.png", null, 0), null, 1, 1))
        val image = KindStyle(KeyFill.Image(NineSlice("k.png", Insets(1, 2, 3, 4), 1)), KeyPressed.Darken)
        val text = ThemeLookWriter.write(ThemeLookFile("ends", true, look.copy(keys = look.keys.copy(letter = image))))
        val least = ranges.entries.fold(text) { t, (name, range) -> put(t, name, range.first) }
        val most = ranges.entries.fold(text) { t, (name, range) -> put(t, name, range.last) }
        return listOf(least, most) +
            ranges.flatMap { (name, range) -> listOf(put(least, name, range.first - 1), put(most, name, range.last + 1)) }
    }

    /** What kotlinx takes in a file before 3.0 and a stricter reader would not. */
    private fun loose(old: String): List<String> {
        val taken = mapOf(
            "isDark" to "\"fal\u017fe\"", "name" to "\"\\b\\t\\n\\f\\r\\/\"", "keyTextColor" to "\" 5\"",
            "altKeyTextColor" to "\"50e0-1\"", "accentKeyTextColor" to "\"5e-+1\"", "barColor" to "\"0e1-1\"",
        )
        return listOf(taken.entries.fold(old) { t, (name, value) -> put(t, name, value) }, put(old, "keyTextColor", "\"5e1-1\""))
    }

    /**
     * Files of one name, by an extension of 10 units and of 11 and past the length kept; labels hid under a pressed
     * colour, over images, as Enter and its like hide theirs over nothing else.
     */
    private fun shared(): List<String> {
        val long = "n".repeat(130)
        val paths = listOf("a.nineabcde", "a.tenletters", "${long}1.png", "${long}2.png", "${long}1", "${long}2")
        val look = LookDefaults.look(colours)
        val images = paths.flatMap { listOf("x/$it", "y/$it") }.withIndex().associate { (i, path) ->
            "qwerty/$i" to KeyOverride(KeyFill.Image(NineSlice(path, Insets(0, 0, 0, 0), 1)), null, KeyLabel.Show)
        }
        val image = KeyFill.Image(NineSlice("k.png", Insets(0, 0, 0, 0), 1))
        val hidden = listOf("*/enter", "*/space", "*/backspace").associateWith { KeyOverride(image, null, KeyLabel.Hide) }
        val lit = KindStyle(KeyFill.Color, KeyPressed.Color(5))
        return listOf(
            look.keys.copy(overrides = images), look.keys.copy(space = lit, overrides = hidden),
            look.keys.copy(enter = lit, overrides = hidden),
        ).map { ThemeLookWriter.write(ThemeLookFile("shared", false, look.copy(keys = it))) }
    }

    fun random(count: Int): List<String> = List(count) { i ->
        val r = Random(i)
        val whole = if (r.nextInt(4) == 0) {
            older(r, listOf("1.0", "2.0", "2.1", "").random(r))
        } else {
            ThemeLookWriter.write(ThemeLookFile(names.random(r), r.nextBoolean(), look(r)))
        }
        val made = when (r.nextInt(5)) {
            0, 1 -> whole
            2 -> typo(whole, r)
            else -> (1..r.nextInt(1, 3)).fold(whole) { t, _ -> edited(t, r) }
        }
        escapedHalves(made)
    }

    // a file's bytes hold no half of a surrogate pair: only an escape says one
    private fun escapedHalves(text: String) = buildString {
        text.forEachIndexed { i, c ->
            val whole = c.isHighSurrogate() && text.getOrNull(i + 1)?.isLowSurrogate() == true ||
                c.isLowSurrogate() && text.getOrNull(i - 1)?.isHighSurrogate() == true
            if (c.isSurrogate() && !whole) append("\\u").append(c.code.toString(16)) else append(c)
        }
    }

    private fun typo(text: String, r: Random): String {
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

    private const val MARK = "\u0002"

    /** One member anywhere in it gone, renamed, given twice or another value; text no longer JSON is left. */
    private fun edited(text: String, r: Random): String {
        val root = runCatching { Json.parseToJsonElement(text) }.getOrNull() as? JsonObject ?: return text
        val parts = edit(root, r, 5).toString().split("\"\\u0002\"")
        return parts.drop(1).fold(parts[0]) { s, p -> s + values.random(r) + p }.replace("\\u0002", "")
    }

    // MARK alone stands for another value, before a name for the name again: a JsonObject holds neither
    private fun edit(e: JsonElement, r: Random, deeper: Int): JsonElement = when (e) {
        is JsonArray -> JsonArray(e.mapIndexed { i, v -> if (i == 0) JsonPrimitive(MARK) else v })
        !is JsonObject -> JsonNull
        else -> {
            val key = e.keys.randomOrNull(r)
            val inner = key?.let(e::getValue)
            when {
                key == null || r.nextInt(12) == 0 -> JsonObject(e + ("extra" to JsonPrimitive(1)))
                inner is JsonObject && r.nextInt(6) < deeper || inner is JsonArray && r.nextInt(3) == 0 ->
                    JsonObject(e + (key to edit(inner, r, deeper - 1)))
                r.nextInt(8) == 0 -> JsonObject(e - key)
                r.nextInt(8) == 0 -> (badKeys + keys).random(r).let { JsonObject(e.mapKeys { (k, _) -> if (k == key) it else k }) }
                r.nextInt(8) == 0 -> JsonObject(e + (MARK + key to e.getValue(key)))
                else -> JsonObject(e + (key to JsonPrimitive(MARK)))
            }
        }
    }

    private val since20 = listOf("popupBackgroundColor", "popupTextColor", "genericActiveBackgroundColor", "genericActiveForegroundColor")
    private val since21 = listOf("candidateTextColor", "candidateLabelColor", "candidateCommentColor")

    /** A theme of [version] (none written for ""), sometimes with what it need not have. */
    private fun older(r: Random, version: String): String {
        val absent = when (version) {
            "2.1" -> emptyList()
            "2.0" -> since21
            else -> since20 + since21
        }
        val now = Json.parseToJsonElement(ThemeLookWriter.write(ThemeLookFile("", false, look(r)))).jsonObject
        val fields = ArrayList<String>()
        now.getValue("palette").jsonObject.entries.take(COLOURS_21).filter { (k, _) -> k !in absent || r.nextInt(4) == 0 }
            .mapTo(fields) { (k, v) -> "\"$k\":" + if (r.nextInt(60) == 0) "\"$v\"" else "$v" }
        fields += "\"name\":" + JsonPrimitive(names.random(r))
        fields += "\"isDark\":" + r.nextBoolean()
        if (version != "") fields += "\"version\":\"$version\""
        when (r.nextInt(6)) {
            0 -> Unit
            1 -> fields += "\"backgroundImage\":null"
            2 -> fields += "\"backgroundImage\":" + values.random(r)
            else -> fields += "\"backgroundImage\":" + olderPicture(r)
        }
        return fields.shuffled(r).joinToString(",", "{", "}")
    }

    private fun olderPicture(r: Random): String {
        val rect = listOf("null", "{}", "5", """{"bottom":400,"left":10,"right":300,"top":20}""", """{"left":10}""").random(r)
        return listOfNotNull(
            "\"croppedFilePath\":" + JsonPrimitive(files.random(r)),
            "\"srcFilePath\":" + JsonPrimitive(files.random(r)),
            "\"cropRect\":$rect".takeIf { r.nextInt(4) > 0 },
            "\"brightness\":${r.nextInt(102)}".takeIf { r.nextBoolean() },
            "\"cropRotation\":${listOf(0, 90, 45, 360).random(r)}".takeIf { r.nextInt(3) == 0 },
        ).joinToString(",", "{", "}")
    }

    private const val COLOURS_21 = 21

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

    private fun look(r: Random): ThemeLook {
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
