/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.json

import org.fcitx.fcitx5.android.scene.Parsed
import kotlin.test.Test
import kotlin.test.assertEquals
import kotlin.test.assertIs

class JsonTest {
    @Test
    fun badJsonIsAProblemWithItsLine() {
        val bad = listOf(
            "", "{", "{\"a\":1,}", "[1 2]", "{\"a\" 1}", "\"\\x\"", "\"a\nb\"", "{} x", "01", "-", "1.", "tru", "{\"a\":1,\"a\":2}",
            "\"\\u12\"", "[", "{a:1}", "'a'", "nul",
        )
        for (text in bad) assertIs<Parsed.Failed>(Json.parse(text), text)
        assertEquals(3, Json.parse("{\n\"a\": 1,\n\"a\": 2}").problems().single().line)
    }

    @Test
    fun jsonReadsAsWritten() {
        val v = Json.parse("\uFEFF { \"a\" : [ -1.5e3 , true , false , null , \"\\\"\\\\\\/\\b\\f\\n\\r\\t\\u00e9\\u4E2D\" ] , \"b\" : {} }").orNull()
        val o = assertIs<JsonValue.Object>(v)
        assertEquals(listOf("a", "b"), o.members.keys.toList())
        val items = assertIs<JsonValue.Array>(o.members["a"]).items
        assertEquals("-1.5e3", assertIs<JsonValue.Number>(items[0]).text)
        assertEquals(true, assertIs<JsonValue.Bool>(items[1]).value)
        assertEquals(false, assertIs<JsonValue.Bool>(items[2]).value)
        assertIs<JsonValue.Null>(items[3])
        assertEquals("\"\\/\b\u000C\n\r\té中", assertIs<JsonValue.Str>(items[4]).value)
        assertEquals(emptyMap(), assertIs<JsonValue.Object>(o.members["b"]).members)
        assertIs<JsonValue.Array>(Json.parse("[]").orNull())
    }

    @Test
    fun deepNestingIsAProblem() {
        fun nested(n: Int) = "[".repeat(n) + "]".repeat(n)
        assertIs<Parsed.Ok<JsonValue>>(Json.parse(nested(Json.MAX_DEPTH)))
        assertIs<Parsed.Failed>(Json.parse(nested(Json.MAX_DEPTH + 1)))
        assertIs<Parsed.Failed>(Json.parse(nested(100_000)))
        fun objects(n: Int) = "{\"a\":".repeat(n) + "1" + "}".repeat(n)
        assertIs<Parsed.Ok<JsonValue>>(Json.parse(objects(Json.MAX_DEPTH)))
    }

    @Test
    fun overLongIsAProblem() {
        val longest = "a".repeat(Json.MAX_STRING)
        assertEquals(longest, assertIs<JsonValue.Str>(Json.parse("\"$longest\"").orNull()).value)
        assertIs<Parsed.Failed>(Json.parse("\"${longest}a\""))
        // an escape counts as the character it is
        assertIs<Parsed.Failed>(Json.parse("\"" + "\\u0041".repeat(Json.MAX_STRING + 1) + "\""))
        assertIs<Parsed.Failed>(Json.parse(" ".repeat(Json.MAX_CHARS) + "1"))
    }
}
