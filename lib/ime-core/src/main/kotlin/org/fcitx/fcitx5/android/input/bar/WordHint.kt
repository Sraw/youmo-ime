/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.input.bar

import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.host.Capability

/** The toolbar's 单词提示: English's [EngineSettings.ENGLISH_SUGGEST], the switch of its settings page, flipped on the bar. */
object WordHint {

    /** Not where English never suggests ([Capability.NO_WORD_HINTS]): there the switch would change nothing. */
    fun offered(im: String, capabilities: Long) = im == InputMethodCatalog.ENGLISH && capabilities and Capability.NO_WORD_HINTS == 0L

    /** On unless set off, as EngineOptions reads the English page's [options]. */
    fun on(options: Map<String, String>?) = options?.get(EngineSettings.ENGLISH_SUGGEST) != OFF

    /** The English page's values a tap sets. */
    fun flipped(options: Map<String, String>?) = mapOf(EngineSettings.ENGLISH_SUGGEST to if (on(options)) OFF else ON)

    private const val ON = "True"
    private const val OFF = "False"
}
