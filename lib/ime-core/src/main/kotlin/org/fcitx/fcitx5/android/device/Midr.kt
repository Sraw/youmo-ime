/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.device

/** MIDR_EL1's fields as one value; which core it is, lib/engine-rs/settings/src/device.rs says. */
object Midr {
    fun of(implementer: Long, variant: Long, part: Long, revision: Long): Long =
        (implementer and 0xff shl 24) or (variant and 0xf shl 20) or (0xfL shl 16) or (part and 0xfff shl 4) or (revision and 0xf)
}
