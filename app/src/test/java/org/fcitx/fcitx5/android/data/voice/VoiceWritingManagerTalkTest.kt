/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.data.voice

import org.fcitx.fcitx5.android.FcitxApplication
import org.fcitx.fcitx5.android.core.HostConfigDir
import org.fcitx.fcitx5.android.core.phoneStorage
import org.fcitx.fcitx5.android.host.ConfigHome
import org.fcitx.fcitx5.android.input.voice.VoiceWriting
import org.fcitx.fcitx5.android.input.voice.VoiceWriting.Rule
import org.fcitx.fcitx5.android.uat.write
import org.junit.Assert.assertEquals
import org.junit.Assert.assertSame
import org.junit.Test
import org.junit.runner.RunWith
import org.robolectric.RobolectricTestRunner
import org.robolectric.annotation.Config
import java.io.File

/** [VoiceWritingManager] over the app's own file, which needs Robolectric's data directory; the rest is plain [VoiceWritingManagerTest]. */
@RunWith(RobolectricTestRunner::class)
@Config(application = FcitxApplication::class)
class VoiceWritingManagerTalkTest {

    // put there by other than write (a restore): a talk reads it anew by its time or its length alone; gone, no rule
    @Test
    fun aTalkReadsAFileReplacedUnderItAnewAndNoneOnceItIsGone() {
        phoneStorage()
        val file = File(HostConfigDir.inUse(ConfigHome.DATA).dir, VoiceWritingManager.FILE)
        fun said() = VoiceWritingManager.writing(false).write("微信")
        try {
            VoiceWritingManager.write(listOf(Rule("微信", "WeChat")))
            assertEquals("WeChat", said())
            val time = file.lastModified() + 2000
            file.writeText(VoiceWriting.format(listOf(Rule("微信", "Weixin")), emptyList()))
            file.setLastModified(time)
            assertEquals("of one length, another time", "Weixin", said())
            file.writeText(VoiceWriting.format(listOf(Rule("微信", "WX")), emptyList()))
            file.setLastModified(time)
            assertEquals("of one time, another length", "WX", said())
            file.delete()
            assertSame(VoiceWriting.NONE, VoiceWritingManager.writing(false))
        } finally {
            VoiceWritingManager.write(emptyList())
        }
    }
}
