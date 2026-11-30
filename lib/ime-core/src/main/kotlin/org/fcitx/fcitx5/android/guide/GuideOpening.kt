/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android.guide

/**
 * When the settings' activity asks [GuidePolicy], told its lifecycle's events: at an opening ([entry] how it came) and at a
 * return after the user left the app; not back from a picker, a permission's dialog or the system's settings a page there
 * opened, which would put the guide over that page. [decide]: what a recreated one restores ([saved]), null for a new one.
 */
class GuideOpening(private var entry: GuidePolicy.Entry = GuidePolicy.Entry.LAUNCHER, decide: Boolean? = null) {

    private var decideAtResume = decide ?: true
    private var away = false
    private var opening = false

    /** The entry to decide by now, null for nothing; the entry is used once, every later one is the launcher's. */
    fun resumed(): GuidePolicy.Entry? {
        opening = false
        // a leave that ended without a stop (a translucent page, a permission's dialog) was no leave
        away = false
        if (!decideAtResume) return null
        decideAtResume = false
        return entry.also { entry = GuidePolicy.Entry.LAUNCHER }
    }

    fun restarted() {
        if (away) decideAtResume = true
    }

    /** The user leaving, as Android also says it for a page this one opens; why an engine read in flight is dropped. */
    fun userLeft(): String {
        if (!opening) away = true
        return if (opening) "page opened" else "left"
    }

    /** Why an engine read in flight is dropped by a pause; null for a rotation's, which the new one asks again. */
    fun paused(changingConfigurations: Boolean): String? = "not resumed".takeUnless { changingConfigurations }

    /** A page this one opens, as a picker; [notOpened] where it could not. */
    fun opened() {
        opening = true
    }

    fun notOpened() {
        opening = false
    }

    /** Another intent: decided at the next resume, by its [entry]. */
    fun newIntent(entry: GuidePolicy.Entry) {
        this.entry = entry
        decideAtResume = true
    }

    /** To restore after a rotation: a page in use stays as it is, an engine read the home page was waiting for is asked again. */
    fun saved(reading: Boolean): Boolean = decideAtResume || away || reading

    /** The engine answered: shown only still in front ([started], no rotation going on) and with no page opened meanwhile. */
    fun answered(started: Boolean, changingConfigurations: Boolean): Boolean = started && !changingConfigurations && !opening
}
