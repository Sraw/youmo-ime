/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.glide

/**
 * Letter key centres: x in key widths, y in [ROW_HEIGHT]s, as the app measures the shown keys; a letter may have two
 * keys (split keyboard). [keys] as given: the Rust engine's binding hands them across.
 */
class GlideLayout(val keys: List<Pair<Char, Pair<Float, Float>>>) {

    constructor(centres: Map<Char, Pair<Float, Float>>) : this(centres.toList())

    companion object {
        /** Row height in key widths (keys 1.4 times as tall as wide): the engine's radii unit. */
        const val ROW_HEIGHT = 1.4f
    }
}
