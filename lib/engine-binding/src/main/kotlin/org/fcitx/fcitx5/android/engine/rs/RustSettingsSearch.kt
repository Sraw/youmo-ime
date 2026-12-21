/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettingEntry
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettingKind
import org.fcitx.fcitx5.android.engine.rs.ffi.RsSettingsSearch
import org.fcitx.fcitx5.android.engine.rs.ffi.settingsWorthAValue
import org.fcitx.fcitx5.android.ui.search.SettingsSearch

/**
 * Settings search on `youmo-settings`', the one every platform searches with.
 * Throws a [LinkageError] where the library does not load.
 */
class RustSettingsSearch<T>(entries: List<SettingsSearch.Entry<T>>) {
    private val entries = entries.toList()

    private val search = RsSettingsSearch(
        this.entries.map {
            RsSettingEntry(
                it.title.wellFormed(), it.summary.wellFormed(), it.path.map { p -> p.wellFormed() }, it.id, kindOf(it.kind),
                it.keywords.map { k -> k.wellFormed() }, it.demoted,
            )
        },
    )

    fun find(query: String, limit: Int = LIMIT): List<SettingsSearch.Found<T>> =
        search.find(query.wellFormed(), limit.coerceAtLeast(0).toUInt()).map { SettingsSearch.Found(entries[it.at.toInt()], it.alias) }

    companion object {
        private const val LIMIT = 50

        fun isWorthAValue(label: String): Boolean = settingsWorthAValue(label.wellFormed())

        private fun kindOf(kind: SettingsSearch.Kind) = when (kind) {
            SettingsSearch.Kind.PAGE -> RsSettingKind.PAGE
            SettingsSearch.Kind.SETTING -> RsSettingKind.SETTING
            SettingsSearch.Kind.VALUE -> RsSettingKind.VALUE
            SettingsSearch.Kind.COMMAND -> RsSettingKind.COMMAND
        }
    }
}
