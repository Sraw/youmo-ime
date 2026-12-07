/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.ui.main.settings

import android.os.Looper
import androidx.preference.PreferenceFragmentCompat
import androidx.preference.PreferenceGroup
import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.R
import org.fcitx.fcitx5.android.core.FakeHostApi
import org.fcitx.fcitx5.android.core.HostApi
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.data.pack.TestShelves
import org.fcitx.fcitx5.android.engine.runtime.UserWord
import org.fcitx.fcitx5.android.uat.SettingsHarness
import org.fcitx.fcitx5.android.until
import org.junit.After
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.Shadows.shadowOf
import org.robolectric.annotation.Config
import org.robolectric.annotation.GraphicsMode
import java.io.IOException
import java.time.Duration

@RunWith(RobolectricTestRunner::class)
@GraphicsMode(GraphicsMode.Mode.NATIVE)
@Config(application = FcitxApplication::class, qualifiers = "w393dp-h851dp-port-440dpi")
class UserWordsFragmentTest {

    private val api = FakeHostApi()

    // a door with no data behind it throws: the page's own coroutine had no handler
    private val noData = object : HostApi by api {
        override suspend fun userWordCounts(): Map<UserWord.Kind, Int> = throw IOException("the text pack is Missing")
    }

    private val st = SettingsHarness(api, host = noData)

    @After
    fun close() {
        st.close()
        TestShelves.use()
    }

    private fun summaries(group: PreferenceGroup): List<String> = (0 until group.preferenceCount).flatMap { i ->
        val p = group.getPreference(i)
        listOf(p.summary?.toString().orEmpty()) + ((p as? PreferenceGroup)?.let(::summaries) ?: emptyList())
    }

    @Test
    fun countsWithoutAnEngineSayWhy() {
        phoneStorage()
        TestShelves.use(text = false)
        st.open(SettingsRoute.UserWords)
        val why = st.s(R.string.engine_pack_first)
        until("said", { summaries((st.page as PreferenceFragmentCompat).preferenceScreen) }, step = { shadowOf(Looper.getMainLooper()).idleFor(Duration.ofMillis(100)) }) {
            summaries((st.page as PreferenceFragmentCompat).preferenceScreen).count { it == why } > UserWord.Kind.entries.size
        }
    }
}
