/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android

import android.content.ComponentName
import android.os.SystemClock
import androidx.test.platform.app.InstrumentationRegistry
import androidx.test.uiautomator.UiDevice
import org.fcitx.fcitx5.android.daemon.HostDaemon
import org.fcitx.fcitx5.android.input.FcitxInputMethodService

private val instrumentation get() = InstrumentationRegistry.getInstrumentation()
private val device get() = UiDevice.getInstance(instrumentation)
private val pkg get() = instrumentation.targetContext.packageName
private val self get() = ComponentName(pkg, FcitxInputMethodService::class.java.name)

private fun shell(command: String) = device.executeShellCommand(command).trim()

private fun setting(name: String) = shell("settings get secure $name").takeIf { it.isNotEmpty() && it != "null" }

private fun names(setting: String?) = setting.orEmpty().split(':').mapNotNull { ComponentName.unflattenFromString(it.substringBefore(';')) }

/**
 * fcitx is one per process: a test's engine would share events and data with this app's bound input method, which `Fcitx`'s
 * guard does not check. Where this app is the device's keyboard (uat.py packs selects it) another enabled one is selected,
 * the enabled list left alone, and the service waited out of this process.
 */
fun unbindThisInputMethod() {
    if (self in names(setting("default_input_method"))) {
        val other = shell("ime list -s").lines().map { it.trim() }
            .firstOrNull { it.isNotEmpty() && ComponentName.unflattenFromString(it)?.packageName != pkg }
        checkNotNull(other) { "this app is the only keyboard enabled: enable another first (adb shell ime enable <id>)" }
        shell("ime set $other")
    }
    check(self !in names(setting("default_input_method"))) { "the device's keyboard is still this app: select another first (adb shell ime set <id>)" }
    // the service's record goes before its onDestroy has run here; that run's disconnect stops the host under the lock
    // hasClient takes, so no client left is the host stopped. Asked off the main thread: one stuck fails here, not hangs
    val until = SystemClock.uptimeMillis() + UNBIND_WAIT_MS
    while (self.className in shell("dumpsys activity services $pkg") || HostDaemon.hasClient()) {
        check(SystemClock.uptimeMillis() < until) { "this app's input method is still bound in this process, or another client holds the host" }
        SystemClock.sleep(UNBIND_STEP_MS)
    }
}

/** The device's keyboards as found, put back by [putBack]; [disableThis] takes this app's off the enabled list meanwhile. */
class DeviceKeyboards private constructor(private val enabled: String?, private val chosen: String?) {
    fun disableThis() {
        unbindThisInputMethod()
        if (self in names(enabled)) shell("ime disable ${self.flattenToShortString()}")
    }

    fun putBack() {
        enabled?.let { shell("settings put secure enabled_input_methods $it") }
        chosen?.let { shell("ime set $it") }
    }

    companion object {
        fun save() = DeviceKeyboards(setting("enabled_input_methods"), setting("default_input_method"))
    }
}

private const val UNBIND_WAIT_MS = 10_000L
private const val UNBIND_STEP_MS = 100L
