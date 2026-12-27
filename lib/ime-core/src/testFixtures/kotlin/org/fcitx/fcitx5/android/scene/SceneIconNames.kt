/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene

/** The icon names a theme may write, and where each is drawn in its square. */
object SceneIconNames {
    private const val FILE = "icons.rs"

    val RETURN = names("RETURN")
    val COMMANDS = names("COMMANDS")
    val KEYS = names("KEYS")
    val TOOLBAR = names("TOOLBAR")
    val PANEL = names("PANEL")
    val SHORT_TEXT = SceneConsts.one(FILE, "SHORT_TEXT")
    val ALL: Set<String> = (RETURN + KEYS + SHORT_TEXT + COMMANDS + TOOLBAR + PANEL).toSet()

    /** Left, top, right, bottom of 24. */
    val INK: Map<String, List<Double>> = Regex("\\(\"([a-z0-9-]+)\", Ink\\(([^)]*)\\)\\)").findAll(SceneConsts.source(FILE))
        .associate { it.groupValues[1] to it.groupValues[2].split(',').map { n -> n.trim().toDouble() } }

    private fun names(of: String) = SceneConsts.strings(FILE, of)
}
