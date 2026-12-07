/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.prefs

import android.content.Context
import kotlinx.serialization.json.Json
import kotlinx.serialization.json.JsonObject
import kotlinx.serialization.json.JsonPrimitive
import kotlinx.serialization.json.booleanOrNull
import kotlinx.serialization.json.doubleOrNull
import kotlinx.serialization.json.jsonArray
import kotlinx.serialization.json.jsonObject
import kotlinx.serialization.json.jsonPrimitive
import kotlinx.serialization.json.longOrNull
import org.fcitx.fcitx5.android.BuildConfig
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.data.theme.ThemePrefs
import org.junit.Assert.assertEquals
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.RuntimeEnvironment
import org.robolectric.annotation.Config
import java.io.File

/**
 * The shared schema (lib/engine-rs/settings/export/settings/schema.json, the Rust table's export) holds every key AppPrefs and ThemePrefs
 * declare with the same type, default and range; what Kotlin says is written to build/settings-kotlin.tsv to compare by eye.
 */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class SettingsSchemaTest {

    private data class Row(val key: String, val store: String, val type: String, val default: String, val range: String, val values: String)

    @Test
    fun theSchemaHoldsEveryKotlinSettingAsDeclared() {
        val app = AppPrefs.getInstance()
        val sp = RuntimeEnvironment.getApplication().getSharedPreferences("settings-schema-test", Context.MODE_PRIVATE)
        val kotlin = listOf(app.internal, app.keyboard, app.candidates, app.clipboard, app.symbols, app.advanced).flatMap { rows(it, "app") } +
            rows(ThemePrefs(sp), "theme")
        File("build/settings-kotlin.tsv").writeText(kotlin.joinToString("") { "${it.key}\t${it.store}\t${it.type}\t${it.default.replace("\n", "\\n")}\t${it.range}\t${it.values}\n" })
        val schema = Json.parseToJsonElement(File(SCHEMA).readText()).jsonObject.getValue("settings").jsonArray
            .map { it.jsonObject }
            // an input method page's sections are InputMethodSettings', SettingConditionsTest's
            .filter { it.string("store") != "engine" && !(it.string("store") == "row" && it["page"]?.jsonPrimitive?.content.orEmpty().startsWith("im:")) }.associate { it.string("key") to row(it) }
        val problems = kotlin.mapNotNull { k ->
            val s = schema[k.key] ?: return@mapNotNull "not in the schema: $k"
            // a range or list Kotlin keeps only in code (a hidden twin, a list without UI) is the schema's to say
            val same = s.copy(range = if (k.range.isEmpty()) "" else s.range, values = if (k.values.isEmpty()) "" else s.values)
            "differs: kotlin $k, schema $s".takeIf { same != k }
        } + (schema.keys - kotlin.map { it.key }.toSet()).map { "not in Kotlin: $it" }
        assertEquals("", problems.joinToString("\n"))
    }

    private fun rows(provider: ManagedPreferenceProvider, store: String): List<Row> {
        val ranges = HashMap<String, String>()
        val values = HashMap<String, String>()
        val rows = ArrayList<Row>()
        for (ui in provider.managedPreferencesUi) when (ui) {
            is ManagedPreferenceUi.SeekBarInt -> ranges[ui.key] = "${ui.min}..${ui.max}/${ui.step}"
            is ManagedPreferenceUi.EditTextInt -> ranges[ui.key] = "${ui.min}..${ui.max}/1"
            is ManagedPreferenceUi.TwinSeekBarInt -> listOf(ui.key, ui.secondaryKey).forEach { ranges[it] = "${ui.min}..${ui.max}/${ui.step}" }
            is ManagedPreferenceUi.StringList<*> -> values[ui.key] = ui.entryValues.joinToString(",") { encode(it) }
            is ManagedPreferenceUi.Levels, is ManagedPreferenceUi.Choice -> rows += Row(ui.key, "row", "row", "", "", "")
            else -> Unit
        }
        return provider.managedPreferences.values.map { p ->
            val d = p.defaultValue
            val type = when {
                p is ManagedPreference.PBool -> "bool"
                p is ManagedPreference.PInt -> "int"
                p is ManagedPreference.PFloat -> "float"
                d is Enum<*> -> "choice"
                else -> "text"
            }
            val listed = values[p.key] ?: (d as? Enum<*>)?.declaringJavaClass?.enumConstants.orEmpty().joinToString(",") { it.name }
            Row(p.key, store, type, encode(d), ranges[p.key].orEmpty(), listed)
        } + rows
    }

    private fun encode(v: Any): String = when (v) {
        is Enum<*> -> v.name
        // a debug build draws material by default; the schema has what a release ships
        is Theme -> if (BuildConfig.DEBUG) v.name.replace("material#", "pixel#") else v.name
        is Float -> v.toDouble().toString()
        else -> v.toString()
    }

    private fun row(o: JsonObject): Row {
        val type = o.string("type")
        val d = o["default"]?.jsonPrimitive
        val default = when {
            d == null -> ""
            d.isString -> d.content
            type == "float" -> d.doubleOrNull.toString()
            else -> (d.booleanOrNull ?: d.longOrNull).toString()
        }
        val range = if (type == "int") "${o.long("min")}..${o.long("max")}/${o.long("step")}" else ""
        val values = o["values"]?.jsonArray?.joinToString(",") { it.jsonPrimitive.content }.orEmpty()
        val store = o.string("store")
        return Row(o.string("key"), store, if (store == "row") "row" else type, default, if (store == "row") "" else range, values)
    }

    private fun JsonObject.string(name: String) = getValue(name).jsonPrimitive.content
    private fun JsonObject.long(name: String) = (getValue(name) as JsonPrimitive).longOrNull

    private companion object {
        const val SCHEMA = "../lib/engine-rs/settings/export/settings/schema.json"
    }
}
