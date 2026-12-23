/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

/**
 * 双拼's stored scheme read as 0.5 has the schemes (小鹤 default). Runs on every config read and depends only on its
 * inputs, so a config not written back reads the same again: none stored on an [upgrade], empty or unknown becomes
 * 自然码 (0.4's unwritten default) silently; anything else stays, 0.4's other schemes the user's own now.
 */
object SchemeMigration {

    /** [stored] null: none in the config; returns null for nothing to change. */
    fun settle(stored: String?, upgrade: Boolean): String? =
        EngineSettings.ZIRANMA.takeIf { upgrade && (stored == null || !EngineSettings.isScheme(stored)) }
}
