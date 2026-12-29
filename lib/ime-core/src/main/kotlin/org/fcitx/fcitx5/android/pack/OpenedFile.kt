/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.pack

/** A file another app opens with this one, as Rust's `backup::opened_file` tells it. */
enum class OpenedFile {
    PACK,
    BACKUP,
    THEME,
    LAYOUT,
    SCHEME,
    DICTIONARY,

    /** Nothing the app imports. */
    OTHER,
    ;

    companion object {
        /** A backup's first entry (Rust's `backup::MANIFEST`). */
        const val BACKUP_MANIFEST = "youmo-backup.json"
    }
}
