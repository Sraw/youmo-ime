/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.learn

/** The order of tiers is the list's, except V (wherever [rank]'s first puts it) and ALONE (right before or after V, by how the code reads). */
enum class Tier { PINNED, FIRST_HERE, ACROSS, ALONE, USED, FLOORED, LIFTED, MINE, DICTIONARY, IMPORTED }
