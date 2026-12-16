/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.device

/** The profile's storage: [write] is synchronous (a process may die right after it), a null value removes its key. */
interface ProfileStore {
    fun read(): Map<String, String>
    /** False where it did not reach the disk. */
    fun write(values: Map<String, String?>): Boolean
}

/** What only native code does of the self-trial; absent where the native library did not load. */
interface SdotChecks : Affinity {
    /** One SDOT dot product on the calling thread, already pinned to [cpu] alone. */
    fun sdotSelfTest(cpu: Int): SdotResult
}

enum class SdotResult { PASSED, ELSEWHERE, FAILED }
