/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.clipboard

/** A clipboard entry cut into 「切词」's pieces. */
object ClipboardChunks {

    data class Chunk(val text: String, val from: Int, val to: Int)
}
