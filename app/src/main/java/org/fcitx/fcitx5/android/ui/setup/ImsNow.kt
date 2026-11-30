/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.setup

import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.data.prefs.AppPrefs
import org.fcitx.fcitx5.android.engine.InputMethodCatalog
import org.fcitx.fcitx5.android.engine.runtime.EngineSettings
import org.fcitx.fcitx5.android.guide.ImPicks

/** The input methods enabled, pinyin's keyboard and 双拼's scheme, as the guide and the intros read them. */
suspend fun HostApi.imsNow(prefs: AppPrefs = AppPrefs.getInstance()): ImPicks.Now = ImPicks.Now(
    enabledIme().map { it.uniqueName },
    prefs.keyboard.pinyinKeyboard.getValue().keyboard,
    imOptions(InputMethodCatalog.SHUANGPIN)?.get(EngineSettings.SHUANGPIN_PROFILE) ?: EngineSettings.XIAOHE,
)
