/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.voice.funasr

/** Ticks while speaking, or each part's text only once it ends; never back up within a talk once down. */
enum class Tier { STREAM, PART_BY_PART }
