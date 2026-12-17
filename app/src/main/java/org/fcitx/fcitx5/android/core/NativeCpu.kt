/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.core

import timber.log.Timber

/** [CpuNative] in libyoumo-cpu: not in libyoumo-handwriting, which would load onnxruntime at the first key. */
object NativeCpu : CpuNative {
    /** Null where the library does not load. */
    val loaded: CpuNative? by lazy {
        try {
            System.loadLibrary("youmo-cpu")
            this
        } catch (e: UnsatisfiedLinkError) {
            Timber.w(e, "youmo-cpu did not load; nothing is pinned, SDOT not tried")
            null
        }
    }

    /** Zeros off arm64, where AT_HWCAP's bits mean other things. */
    external override fun hwcaps(): LongArray

    external override fun affinityGet(): Long

    external override fun affinitySet(mask: Long): Long

    external override fun sdotSelfTest(cpu: Int): Int
}
