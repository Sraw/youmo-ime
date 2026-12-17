/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn.backup

/** A backup's first record: where and when it came from. */
data class BackupHead(
    val time: Long,
    /** The typing day reached: what another install's days are shifted by. */
    val day: Int,
    /** 0 if unknown (a bare `learn.log`, an older build's files). */
    val installId: Long,
    val kind: Int,
    val version: String = "",
) {
    companion object {
        const val AUTO = 0

        /** Saved by the user, or into the settings zip. */
        const val SAVED = 1

        const val BEFORE_RESTORE = 2
    }
}

/** The address bar's learned data, carried opaquely. */
data class AddressData(val counts: String, val addresses: String)

data class BackupInfo(val name: String, val head: BackupHead, val own: Boolean, val size: Long)
