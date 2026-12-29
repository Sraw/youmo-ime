/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.keys

/** A text drawn of variables: what it is filled in from, and what it says at the moment asked. */
class LiveText(val template: String, val now: () -> String)
