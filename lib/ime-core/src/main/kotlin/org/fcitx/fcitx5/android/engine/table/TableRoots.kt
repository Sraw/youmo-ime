/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.table

/** A table's roots (字根) per letter key, as the engine has them: its [names] and [all] of them. */
class TableRoots(val names: Map<Char, String>, val all: Map<Char, List<String>>)

enum class KeyLabels(val key: String) {
    NONE("None"),
    NAMES("Names"),
    ROOTS("Roots"),
    ;

    companion object {
        fun of(key: String): KeyLabels? = entries.firstOrNull { it.key == key }
    }
}
