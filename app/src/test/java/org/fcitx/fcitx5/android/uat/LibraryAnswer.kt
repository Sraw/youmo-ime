/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.uat

import org.fcitx.fcitx5.android.engine.rs.TouchLibrary

/** [block] as at a start where the board crate's library did not load. */
fun <T> withoutLibrary(block: () -> T): T = libraryAnswering(false, block)

/** [block] with every ask of the board crate throwing, as a panic's does: the lazy value's cast fails. */
fun <T> withLibraryThrowing(block: () -> T): T = libraryAnswering("no Boolean", block)

// the process's one answer, kept in TouchLibrary's lazy value
private fun <T> libraryAnswering(answer: Any, block: () -> T): T {
    val loaded = TouchLibrary::class.java.getDeclaredField("loaded\$delegate").apply { isAccessible = true }.get(null) as Lazy<*>
    val was = loaded.value
    check(was == true) { "the tests' library did not load" }
    val value = loaded.javaClass.getDeclaredField("_value").apply { isAccessible = true }
    value.set(loaded, answer)
    try {
        return block()
    } finally {
        value.set(loaded, was)
    }
}
