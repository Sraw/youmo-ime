/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.rs.TouchLibrary

/** [block] as at a start where the board crate's library did not load. */
fun <T> withoutLibrary(block: () -> T): T = libraryAnswering({ false }, block)

/** [block] with every ask of the board crate throwing, as a panic's does (TouchLibrary.panicked's). */
fun <T> withLibraryThrowing(block: () -> T): T = libraryAnswering({ error("a touch's code panicked: a test's") }, block)

private fun <T> libraryAnswering(answer: () -> Boolean, block: () -> T): T {
    check(TouchLibrary.answerInTests == null) { "answered already" }
    TouchLibrary.answerInTests = answer
    try {
        return block()
    } finally {
        TouchLibrary.answerInTests = null
    }
}
