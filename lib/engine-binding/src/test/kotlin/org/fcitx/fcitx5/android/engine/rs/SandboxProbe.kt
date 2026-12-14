/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.engine.rs

import org.fcitx.fcitx5.android.engine.rs.ffi.RsHostSetup
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleFiles
import org.fcitx.fcitx5.android.engine.rs.ffi.RsModuleInputs
import org.fcitx.fcitx5.android.engine.rs.ffi.RustEngine
import org.fcitx.fcitx5.android.engine.rs.ffi.RustHost
import org.fcitx.fcitx5.android.engine.rs.ffi.Time
import org.fcitx.fcitx5.android.engine.rs.ffi.openHost
import org.fcitx.fcitx5.android.host.VirtualHostClock
import java.io.File

/** One class loader's engine and host, as a Robolectric sandbox would make them; [HostSandboxesTest] drives it by name. */
class SandboxProbe {
    private val clock = VirtualHostClock(HostDump.EPOCH)
    private lateinit var engines: RustEngines
    private lateinit var host: RustHost

    private fun t() = Time(clock.now(), clock.uptimeMillis(), 0)

    fun open(parity: String, repo: String) {
        val files = HostDump(File(parity), File(repo))
        engines = RustEngines(RustEngines.Parts(open = files::open, clock = clock, background = false))
        val pkg = File(repo, "app/src/main/host-assets/pkgdata")
        val read = RsModuleFiles(
            punctuation = File(pkg, "punctuation/punc.mb.zh_CN").readText(), punctuationEnabled = true,
            halfWidthAfterLatinOrNumber = false, typePairedTogether = false, chttransEnabled = listOf("engine-pinyin"),
            quickPhraseDirs = emptyList(), mine = emptyList(), used = emptyList(),
        )
        val modules = RsModuleInputs(read, data = HostData.data(HostData.converter(File(repo)), null), background = false)
        host = openHost(engines.rust as RustEngine, t(), RsHostSetup(null, true, false, "HIGH", null), modules).host
        host.activate(t(), 1)
        host.setCapabilities(t(), CAPS)
        host.focus(t(), true)
    }

    /** 繁體's shown text, through the converter this probe's host was given. */
    fun shown(): String = host.shownText(t(), "亚")

    fun close() {
        host.closeHost()
        host.destroy()
        engines.close()
    }

    private companion object {
        const val CAPS = 34L
    }
}
