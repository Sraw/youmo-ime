/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.scene.layout

object PackSeparator {
    sealed interface Rewrite {
        class Done(val text: String) : Rewrite

        class Kept(val why: String) : Rewrite
    }
}
