/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

data class Condition(val anyOf: List<List<Term>>) {
    data class Term(val name: String, val values: Set<String>?, val negated: Boolean) {
        override fun toString(): String = (if (negated) "!" else "") + name + (values?.joinToString("|", "=") ?: "")
    }

    override fun toString(): String = anyOf.joinToString(", ") { it.joinToString(" ") }
}
