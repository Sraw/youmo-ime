/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.host

/** What 清除 dropped on [im]'s [keyboard]; [typable]: it can be typed again, its keys kept by the host. */
data class Retyping(val im: String, val typable: Boolean, val keyboard: Any? = null)
