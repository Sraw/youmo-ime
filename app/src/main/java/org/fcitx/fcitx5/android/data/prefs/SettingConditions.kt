/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.prefs

import org.fcitx.fcitx5.android.data.theme.Theme
import org.fcitx.fcitx5.android.input.keyboard.KeyboardStyles
import org.fcitx.fcitx5.android.input.keyboard.SwipeSlotsCache
import org.fcitx.fcitx5.android.settings.SettingsSchema
import org.fcitx.fcitx5.android.utils.appContext
import org.fcitx.fcitx5.android.utils.vibrator

/** The shared schema's conditions over this app's settings and an input method page's engine options; a key without one fails as it is asked. */
object SettingConditions {

    /**
     * [values]: the settings' values as stored or their defaults, of the instance the row belongs to. Looked up as the row
     * first asks: AppPrefs is made on the main thread as the keyboard starts, the schema read from the APK later
     * (SettingConditionsTest asks every row).
     */
    fun enabled(values: (String) -> Any?, key: String): () -> Boolean {
        val cond by lazy { SettingsSchema.shipped.enabledWhen.getValue(key) }
        return { cond.holds({ normal(values(it)) }, ::fact) }
    }

    /** Over [options] too, an input method page's (`True`/`False`, numbers as text). */
    fun enabledIn(key: String, options: Map<String, String>): Boolean =
        SettingsSchema.shipped.enabledWhen.getValue(key).holds({ engine(options, it) }, ::fact)

    fun shown(key: String): (Map<String, String>) -> Boolean {
        val cond = SettingsSchema.shipped.shownWhen.getValue(key)
        return { options -> cond.holds({ engine(options, it) }, ::fact) }
    }

    /** With [facts] the page itself knows (what a keyboard draws as, the user's layouts listed). */
    fun shown(key: String, options: Map<String, String>, facts: Map<String, Boolean>): Boolean {
        // a misspelt fact would read as false and hide its row for good
        require(SettingsSchema.shipped.facts.containsAll(facts.keys)) { "not a schema fact: ${facts.keys - SettingsSchema.shipped.facts}" }
        return SettingsSchema.shipped.shownWhen.getValue(key).holds({ engine(options, it) }) { facts[it] ?: fact(it) }
    }

    private fun engine(options: Map<String, String>, key: String): Any? = options[key]?.let { v ->
        when (v) {
            "True" -> true
            "False" -> false
            else -> v.toLongOrNull() ?: v
        }
    } ?: stored(key)

    private fun stored(key: String): Any? = normal(AppPrefs.getInstance().valueOf(key))

    private fun normal(v: Any?): Any? = when (v) {
        is Enum<*> -> v.name
        is Int -> v.toLong()
        is Float -> v.toDouble()
        is Theme -> v.name
        else -> v
    }

    private fun fact(name: String): Boolean = when (name) {
        "amplitude_control" -> appContext.vibrator.hasAmplitudeControl()
        "split_dock_offered" -> KeyboardStyles.splitDockOffered(appContext)
        "swipe_strokes" -> SwipeSlotsCache.current.strokes
        else -> false
    }
}
