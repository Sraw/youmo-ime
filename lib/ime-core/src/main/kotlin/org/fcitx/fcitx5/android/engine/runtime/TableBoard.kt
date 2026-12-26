/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.runtime

/** A 码表's keyboards of several letters a key, in the core's order; its session there is the table's name and [session]. */
enum class TableBoard(val session: String) { KEYS18("#keys18"), KEYS14("#keys14"), NINE("#keys9"), OWN("#keysOwn") }
