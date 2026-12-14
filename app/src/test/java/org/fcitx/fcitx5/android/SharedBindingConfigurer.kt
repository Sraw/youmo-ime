/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2026 Fcitx5 for Android Contributors
 */
package org.fcitx.fcitx5.android

import org.robolectric.config.AndroidConfigurer
import org.robolectric.internal.bytecode.InstrumentationConfiguration
import org.robolectric.internal.bytecode.Interceptors
import org.robolectric.internal.bytecode.ShadowProviders

/**
 * Robolectric's configurer (its META-INF/services entry), the Rust binding's generated classes loaded once a JVM: the
 * library keeps one table of callbacks a process, and each sandbox's own binding set it over the others' ("Invalid
 * handle" on an engine's listener or a pack shelf's ports, a refused import).
 */
class SharedBindingConfigurer(providers: ShadowProviders) : AndroidConfigurer(providers) {
    override fun configure(builder: InstrumentationConfiguration.Builder, interceptors: Interceptors) {
        super.configure(builder, interceptors)
        builder.doNotAcquirePackage("org.fcitx.fcitx5.android.engine.rs.ffi.")
    }
}
