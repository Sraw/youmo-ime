/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keyboard

/** Half-typed input when a key does something other than typing (a symbol, quick phrase, unicode), as `RustKeyRules.resolve` says; fcitx is reset after either way. */
object PendingInputPolicy {

    enum class Resolution {
        /** As Space would. */
        SelectFirstCandidate,

        /** Exactly as typed. */
        FinishComposing,

        /** Its letters (Enter's), not a candidate. */
        CommitAsTyped,

        None,
    }
}
