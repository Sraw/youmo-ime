/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

import android.content.Context
import android.content.SharedPreferences
import androidx.core.content.edit
import org.fcitx.fcitx5.android.core.EngineState
import org.fcitx.fcitx5.android.core.InputMethodEntry
import org.fcitx.fcitx5.android.engine.pinyin.ShuangpinScheme
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings

/**
 * The input method a host starts in and the 双拼 scheme its keys are drawn with, kept for the next start: the keyboard
 * draws them till the starting host reports its own, not its placeholder's 26 keys (keys typed meanwhile wait as before).
 */
internal object StartInputMethod {
    data class Kept(val entry: InputMethodEntry, val scheme: ShuangpinScheme)

    private const val FILE = "start-input-method"
    private const val KEY = "kept"

    @Volatile
    private var prefs: SharedPreferences? = null

    private var written: String? = null

    /** Early, as the service is made: SharedPreferences loads on its own thread, so the keyboard's read seldom waits. */
    fun open(ctx: Context) {
        // device-protected: the keyboard starts before the first unlock; opened anew with each service (Android caches the file)
        prefs = ctx.createDeviceProtectedStorageContext().getSharedPreferences(FILE, Context.MODE_PRIVATE)
        written = null
    }

    fun read(): Kept? = prefs?.getString(KEY, null)?.let(::decode)

    /** Written only when changed. */
    fun write(kept: Kept) {
        val text = encode(kept) ?: return
        if (text == written) return
        written = text
        prefs?.edit { putString(KEY, text) }
    }

    /** A host starts in the first enabled input method, whichever was up when it stopped: that one is kept. */
    fun keep(now: InputMethodEntry, enabled: List<InputMethodEntry>) {
        val first = enabled.firstOrNull() ?: now.takeIf { it.uniqueName.isNotEmpty() } ?: return
        write(Kept(first, EngineState.shuangpinScheme))
    }

    /** As a first install (tests). */
    fun forget() {
        written = null
        prefs?.edit(commit = true) { remove(KEY) }
    }

    internal fun encode(kept: Kept): String? {
        val scheme = EngineSettings.SCHEMES.entries.firstOrNull { it.value == kept.scheme }?.key ?: "${kept.scheme.name}${if (kept.scheme.types(';')) ";" else ""}"
        val e = kept.entry
        return listOf(e.uniqueName, e.name, e.icon, e.label, e.languageCode, scheme).joinToString(SEPARATOR)
    }

    internal fun decode(text: String): Kept? {
        val f = text.split(SEPARATOR)
        if (f.size != FIELDS || f[0].isEmpty()) return null
        val own = f[5].removeSuffix(";")
        val scheme = EngineSettings.SCHEMES[f[5]]
            ?: ShuangpinScheme.own(own, semicolon = own != f[5]).takeIf { EngineSettings.isOwnScheme(own) }
            ?: return null
        return Kept(InputMethodEntry(f[0], f[1], f[2], f[3], f[4]), scheme)
    }

    private const val SEPARATOR = "\t"
    private const val FIELDS = 6
}
