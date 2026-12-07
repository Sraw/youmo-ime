/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.settings

import org.fcitx.fcitx5.android.scene.Parsed
import org.fcitx.fcitx5.android.scene.json.Json
import org.fcitx.fcitx5.android.scene.json.JsonValue

/**
 * When a setting's row is enabled or shown, as the shared schema (the Rust `youmo-settings` table's export) says; held to
 * the Rust evaluator by its corpus (SettingCondTest). Values are Boolean, Long, Double or String (an enum by its name).
 */
sealed interface SettingCond {
    fun holds(read: (String) -> Any?, fact: (String) -> Boolean): Boolean

    data class Is(val key: String, val value: Any) : SettingCond {
        override fun holds(read: (String) -> Any?, fact: (String) -> Boolean) = read(key) == value
    }

    data class Not(val cond: SettingCond) : SettingCond {
        override fun holds(read: (String) -> Any?, fact: (String) -> Boolean) = !cond.holds(read, fact)
    }

    data class All(val conds: List<SettingCond>) : SettingCond {
        override fun holds(read: (String) -> Any?, fact: (String) -> Boolean) = conds.all { it.holds(read, fact) }
    }

    data class AnyOf(val conds: List<SettingCond>) : SettingCond {
        override fun holds(read: (String) -> Any?, fact: (String) -> Boolean) = conds.any { it.holds(read, fact) }
    }

    /** One the platform cannot know answers false. */
    data class Fact(val name: String) : SettingCond {
        override fun holds(read: (String) -> Any?, fact: (String) -> Boolean) = fact(name)
    }
}

/** The schema's conditions by setting key; the rest of it (types, defaults, ranges) Android declares itself, held to it by a test. */
class SettingsSchema(
    val enabledWhen: Map<String, SettingCond>,
    val shownWhen: Map<String, SettingCond>,
    val facts: Set<String> = emptySet(),
) {

    companion object {
        /** The schema the app ships, read once. */
        val shipped: SettingsSchema by lazy {
            val text = requireNotNull(SettingsSchema::class.java.getResourceAsStream("/settings/schema.json")) { "no settings schema" }
                .use { it.readBytes().toString(Charsets.UTF_8) }
            parse(text)
        }

        fun parse(text: String): SettingsSchema {
            val root = when (val parsed = Json.parse(text)) {
                is Parsed.Ok -> parsed.value
                is Parsed.Failed -> error("settings schema: ${parsed.problems}")
            }
            val enabled = LinkedHashMap<String, SettingCond>()
            val shown = LinkedHashMap<String, SettingCond>()
            for (setting in (root.member("settings") as JsonValue.Array).items) {
                val key = (setting.member("key") as JsonValue.Str).value
                setting.memberOrNull("enabledWhen")?.let { enabled[key] = cond(it) }
                setting.memberOrNull("shownWhen")?.let { shown[key] = cond(it) }
            }
            val facts = (root.member("facts") as JsonValue.Array).items.map { (it as JsonValue.Str).value }.toSet()
            return SettingsSchema(enabled, shown, facts)
        }

        private fun JsonValue.memberOrNull(name: String) = (this as JsonValue.Object).members[name]

        private fun JsonValue.member(name: String) = requireNotNull(memberOrNull(name)) { "no $name" }

        private fun cond(v: JsonValue): SettingCond {
            val (name, arg) = (v as JsonValue.Object).members.entries.single()
            return when (name) {
                "is" -> (arg as JsonValue.Array).items.let { SettingCond.Is((it[0] as JsonValue.Str).value, value(it[1])) }
                "not" -> SettingCond.Not(cond(arg))
                "all" -> SettingCond.All((arg as JsonValue.Array).items.map(::cond))
                "any" -> SettingCond.AnyOf((arg as JsonValue.Array).items.map(::cond))
                "fact" -> SettingCond.Fact((arg as JsonValue.Str).value)
                else -> error("no condition $name")
            }
        }

        private fun value(v: JsonValue): Any = when (v) {
            is JsonValue.Bool -> v.value
            is JsonValue.Str -> v.value
            is JsonValue.Number -> v.text.toLongOrNull() ?: v.text.toDouble()
            else -> error("no value at line ${v.line}")
        }
    }
}
