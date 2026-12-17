/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.data

/** A file of the engine's is damaged or of another format. */
class DataFormatException(message: String, cause: Throwable? = null) : RuntimeException(message, cause)
