/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.data

/** The characters [EngineTestData.CHAR_LEVELS]'s table is tested by, at its groups' boundaries. */
object TestCharLevels {
    const val AT_3500 = 0x4E59 // 乙: 一级's last
    const val AT_3501 = 0x4E5C // 乜: 二级's first
    const val AT_6500 = 0x4E5E // 乞: 二级's last
    const val AT_6501 = 0x3447 // 㑇: 三级's first, in 扩展 A
    const val AT_8104 = 0x7287 // 犇: 三级
    const val AT_8105 = 0x2C8D9 // 𬣙: 三级's last, in 扩展 B's plane

    /** 髮: traditional, of 发 in the table. */
    const val TRAD = 0x9AEE

    /** 鬱: traditional too, but of 郁, which is not in this table: no group of its own, so [CharLevel.OUT]. */
    const val TRAD_NOT = 0x9B31

    /** 龘: in the basic block, not listed. */
    const val OUT = 0x9F98

    /** 𤝰: in 扩展 B, not listed. */
    const val EXT = 0x24770
}
