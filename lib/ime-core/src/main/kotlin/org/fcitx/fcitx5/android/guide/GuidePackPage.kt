/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

import org.fcitx.fcitx5.android.pack.ImportResult
import org.fcitx.fcitx5.android.pack.PackKind
import org.fcitx.fcitx5.android.pack.PackStatus

/** The guide's 导入文字包 page: each thing said once, its status line first. */
object GuidePackPage {

    /** The skip note (「不导入的话键盘不能打字」) while the keyboard has no text pack it can type with. */
    fun warns(status: PackStatus): Boolean = status !is PackStatus.Ready

    /**
     * Whether [result] only says what the status line ([status], the text pack's) already does: the text pack
     * in use imported, replacing none or an older one of its engine. An older one over a newer is still said.
     */
    fun restates(result: ImportResult, status: PackStatus): Boolean {
        if (result !is ImportResult.Imported || status !is PackStatus.Ready) return false
        val manifest = result.manifest
        val replaced = result.replaced
        return manifest.kind == PackKind.TEXT && status.manifest.sameAs(manifest) &&
            (replaced == null || replaced.engine == manifest.engine && replaced.version <= manifest.version)
    }
}
