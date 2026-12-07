/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.settings

import org.junit.Assert.assertEquals
import org.junit.Assert.assertTrue
import org.junit.Test

/** Each condition of the shipped schema answers as the Rust one does over its corpus (settings/conditions.tsv). */
class SettingCondTest {

    @Test
    @Suppress("DestructuringDeclarationWithTooManyEntries") // the golden line's fields
    fun everyConditionAnswersAsRustDoes() {
        val schema = SettingsSchema.shipped
        val lines = javaClass.getResourceAsStream("/settings/conditions.tsv")!!.bufferedReader().readLines()
        assertTrue(lines.size > 50)
        val wrong = lines.filter { line ->
            val (key, which, values, facts, holds) = line.split('\t')
            val read = values.split(';').filter { it.isNotEmpty() }.associate { kv ->
                val (k, v) = kv.split('=', limit = 2)
                k to when (v[0]) {
                    '-' -> null
                    'b' -> v.substring(2).toBooleanStrict()
                    'i' -> v.substring(2).toLong()
                    'f' -> v.substring(2).toDouble()
                    else -> v.substring(2)
                }
            }
            val on = facts.split(';').toSet()
            val cond = (if (which == "enabled") schema.enabledWhen else schema.shownWhen).getValue(key)
            cond.holds(read::get, on::contains) != holds.toBooleanStrict()
        }
        assertEquals(emptyList<String>(), wrong)
    }

    @Test
    fun aSettingWithNoValueIsNoMatch() {
        val cond = SettingCond.Not(SettingCond.Is("nothing", true))
        assertTrue(cond.holds({ null }, { false }))
        assertEquals(false, SettingCond.AnyOf(emptyList()).holds({ null }, { true }))
    }
}
