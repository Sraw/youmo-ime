/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.engine

/**
 * The app's 按键样式 (横向间距, 纵向间距, 按键圆角, 按键边框) over a 4.0 theme's own keys: the Rust engine lays them on each key's values
 * after the theme's cascade, so it is the real key's (its board, id, role, classes, states, pressed) whatever
 * selectors the theme wrote. A 3.0 theme's look has them written in already (KeyStyleChoice.applyTo): it has
 * none of this. Each null (and [flat] false) is the theme's own ([Env.keyStyle]).
 *
 * - [across], [upDown]: each key's left and right, top and bottom inset, dp, upright and on its side; at 紧凑 the
 *   top and bottom shrunk ([Gap.compact]) as a 3.0 theme's are. The theme's bottom-minus-top is kept about the
 *   level (机械键帽's room for its depth), never above the cell's edge.
 * - [radiusDp]: every key's corners.
 * - [flat] (无边框; the keys are then in `@flat` too, [Env.flat]): every key alike, no fill, border, shadow,
 *   inner shadow, depth or sink, whatever its face was (the owner: what is set is what is drawn, no exceptions;
 *   a skin whose picture carries its letters then shows none, as the user chose). A key of `face="keep"` (a 4.0
 *   pack's 拼, 确定) is flattened too: it is a key. Slots are no keys and keep their face (九键's side column, the
 *   handwriting pad): [flat] is laid on keys alone.
 */
data class KeyStyleOver(
    val across: Level? = null,
    val upDown: Level? = null,
    val radiusDp: Double? = null,
    val flat: Boolean = false,
) {
    /** A level of a setting, dp: upright and on its side. */
    data class Level(val portrait: Int, val landscape: Int)

    /** Whether it changes nothing (every setting following the theme). */
    val none: Boolean get() = across == null && upDown == null && radiusDp == null && !flat
}
