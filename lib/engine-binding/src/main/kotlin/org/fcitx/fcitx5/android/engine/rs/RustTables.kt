/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.tableRoots
import org.fcitx.fcitx5.android.engine.table.TableRoots
import java.util.concurrent.ConcurrentHashMap

/** What the engine knows of its tables without one open. */
object RustTables {
    private val roots = ConcurrentHashMap<Pair<String, Boolean>, TableRoots>()

    /** The roots of the table [im] types with, 98's where [wubi98]: the same ones each time; none for a table without any. */
    fun roots(im: String, wubi98: Boolean = false): TableRoots? =
        roots.getOrPut(im to wubi98) { tableRootsOf(tableRoots(im, wubi98)) }.takeIf { it.all.isNotEmpty() }
}
