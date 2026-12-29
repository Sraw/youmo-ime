/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.settings

import org.fcitx.fcitx5.android.host.EngineOptions
import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.json.Json
import org.fcitx.fcitx5.android.scene.json.JsonValue
import org.junit.Assert.assertEquals
import org.junit.Test

/**
 * The shared schema's engine options (store `engine`) are `conf/androidengine.conf`'s as [EngineOptions] has them: every
 * path, its default, and its kind and range, both as declared and as a value in and out of it is read back.
 * contract: lib/engine-rs/settings/export/settings/schema.json, the Rust table's export, which mutation of this code does not see.
 */
class EngineOptionsSchemaTest {

    private data class Row(val path: String, val type: String, val default: String, val range: String)

    @Test
    fun theSchemaHoldsEveryEngineOptionAsDeclared() {
        val kotlin = declared()
        val schema = schemaRows()
        val problems = kotlin.mapNotNull { k ->
            val s = schema[k.path] ?: return@mapNotNull "not in the schema: $k"
            "differs: kotlin $k, schema $s".takeIf { s != k }
        } + (schema.keys - kotlin.map { it.path }.toSet()).map { "not in Kotlin: $it" } + schema.values.flatMap(::misread)
        assertEquals("", problems.joinToString("\n"))
    }

    // a value in range is kept as read, one out of it is not
    private fun misread(row: Row): List<String> {
        val (inside, outside) = when (row.type) {
            "bool" -> listOf("True", "False") to listOf("true", "1")
            "int" -> row.range.split("..").map(String::toInt).let { (lo, hi) -> listOf("$lo", "$hi") to listOf("${lo - 1}", "${hi + 1}") }
            "text" -> listOf("Ziranma", "MS", "Luan17", "GB Standard", "Sogou", "own-3f9a1c07") to listOf("Nope", "own-1", "own-3F9A1C07")
            else -> row.range.split(",") to listOf("Nope")
        }
        return inside.filter { read(row.path, it) != it }.map { "${row.path}: $it not kept" } +
            outside.filter { read(row.path, it) == it }.map { "${row.path}: $it kept" }
    }

    private fun read(path: String, value: String): String? {
        val text = if ('/' in path) "[${path.substringBefore('/')}]\n${path.substringAfter('/')}=$value\n" else "$path=$value\n"
        return EngineOptions().apply { load(text) }[path]
    }

    private fun declared(): List<Row> {
        val options = EngineOptions()
        val defaults = options.save().leaves()
        return options.entries.flatMap { entry ->
            when (entry) {
                is EngineOptions.Option -> listOf(row(entry.key, entry, defaults))
                is EngineOptions.Group -> entry.options.map { row("${entry.key}/${it.key}", it, defaults) }
                else -> error("no entry $entry")
            }
        }
    }

    private fun row(path: String, option: EngineOptions.Option, defaults: Map<String, String>): Row {
        val default = defaults.getValue(path)
        return when (val kind = option.kind) {
            EngineOptions.Flag -> Row(path, "bool", (default == EngineOptions.TRUE).toString(), "")
            is EngineOptions.Number -> Row(path, "int", default, "${kind.range.first}..${kind.range.last}")
            EngineOptions.Scheme -> Row(path, "text", default, "checked")
            is EngineOptions.Names -> Row(path, "choice", default, kind.names.joinToString(","))
        }
    }

    private fun schemaRows(): Map<String, Row> {
        val text = javaClass.getResourceAsStream("/settings/schema.json")!!.readBytes().toString(Charsets.UTF_8)
        val root = (Json.parse(text) as Parsed.Ok).value as JsonValue.Object
        return (root.members.getValue("settings") as JsonValue.Array).items.map { it as JsonValue.Object }
            .filter { (it.members.getValue("store") as JsonValue.Str).value == "engine" }
            .associate { o ->
                fun str(n: String) = (o.members.getValue(n) as JsonValue.Str).value
                fun num(n: String) = (o.members.getValue(n) as JsonValue.Number).text
                val type = str("type")
                val default = when (val d = o.members.getValue("default")) {
                    is JsonValue.Str -> d.value
                    is JsonValue.Number -> d.text
                    is JsonValue.Bool -> d.value.toString()
                    else -> error("no default")
                }
                val range = when (type) {
                    "int" -> "${num("min")}..${num("max")}"
                    "text" -> str("text")
                    "choice" -> (o.members.getValue("values") as JsonValue.Array).items.joinToString(",") { (it as JsonValue.Str).value }
                    else -> ""
                }
                str("key") to Row(str("key"), type, default, range)
            }
    }
}
