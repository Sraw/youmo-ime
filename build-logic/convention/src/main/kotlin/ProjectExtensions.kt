/*
 * SPDX-License-Identifier: LGPL-2.1-or-later
 * SPDX-FileCopyrightText: Copyright 2024-2026 Fcitx5 for Android Contributors
 */

import com.android.build.api.dsl.ApkSigningConfig
import org.gradle.accessors.dm.LibrariesForLibs
import org.gradle.api.NamedDomainObjectContainer
import org.gradle.api.Project
import org.gradle.api.file.FileCollection
import org.gradle.api.provider.Provider
import org.gradle.kotlin.dsl.the
import java.io.File
import java.nio.file.Files
import kotlin.io.encoding.Base64
import kotlin.io.encoding.ExperimentalEncodingApi

fun Project.runCmd(cmd: String, defaultValue: String = ""): String {
    val output = providers.exec {
        commandLine = cmd.split(" ")
        // a failure (a checkout without .git, say) gives defaultValue instead of failing the configuration
        isIgnoreExitValue = true
    }
    return if (output.result.get().exitValue == 0) {
        output.standardOutput.asText.get().trim()
    } else {
        defaultValue
    }
}

val Project.libs get() = the<LibrariesForLibs>()

/**
 * `rustc -vV` of the toolchain [cargo] builds with in [workspace] (rust-toolchain.toml there, a path's own rustc beside
 * it), read when a cargo task is checked: its input, as cargo would rebuild for a new compiler and Gradle otherwise not.
 */
fun Project.rustcVersion(cargo: String, workspace: File): Provider<String> {
    val rustc = File(cargo).parentFile?.let { File(it, "rustc") }?.takeIf { it.isFile }?.path ?: "rustc"
    return providers.exec {
        workingDir = workspace
        commandLine(rustc, "-vV")
    }.standardOutput.asText
}

/**
 * What youmo-engine-ffi is built from, its cargo tasks' inputs: a file left out changes without the library being built
 * again (ProjectExtensionsTest holds the list to the crates and to their include_str!).
 */
fun Project.engineSources(): FileCollection {
    val root = rootProject.layout.projectDirectory
    return files(
        fileTree(root.dir("lib/engine-rs")) {
            include("Cargo.*", "*/Cargo.toml", "core/src/**", "kernel/src/**", "ffi/src/**", "ffi/build.rs", "host/src/**", "board/src/**", "scene/src/**",
                "settings/src/**", "backup/src/**", "backup/door/**", "zip/src/**", "pack/src/**", "pack/build.rs", "replay/src/**", "voice/src/**", "voice/data/**")
        },
        // what core reads with include_str!
        fileTree(root.dir("lib/ime-core/src/main/resources")) { include("**/lattice/coarse.txt", "**/english/misspellings.txt") },
        // what youmo-pack's build.rs reads: the trusted keys and the formats
        fileTree(root.dir("app")) { include("pack-keys/*.pub", "pack-keys/*.pem", "packs.properties") },
        // the built-in layouts and themes scene reads with include_str!
        fileTree(root.dir("lib/keyboard-scene/src/commonMain")) { include("layouts/*.xml", "themes/*.xml") },
    )
}

val Project.cmakeVersion
    get() = ep("CMAKE_VERSION", "cmakeVersion") { Versions.defaultCMake }

val Project.ndkVersion
    get() = ep("NDK_VERSION", "ndkVersion") { Versions.defaultNDK }

val Project.buildToolsVersion
    get() = ep("BUILD_TOOLS_VERSION", "buildTools") { Versions.defaultBuildTools }

val Project.buildVersionName
    get() = ep("BUILD_VERSION_NAME", "buildVersionName") {
        // only the app's v<version> tags, not the data releases' or upstream's bare ones
        val described = runCmd("git describe --tags --long --match v[0-9]*", "")
        appVersionName(described, Versions.baseVersionName)
    }

/** The version `git describe --long` names (`v0.1.0-5-gabc1234`); with no tag, [base] marked `-untagged`. */
internal fun appVersionName(described: String, base: String): String {
    val (version, commits, hash) = DESCRIBED.matchEntire(described)?.destructured ?: return "$base-untagged"
    return if (commits == "0") version else "$version-$commits-g$hash"
}

private val DESCRIBED = Regex("v(.+)-(\\d+)-g([0-9a-f]+)")

val Project.buildCommitHash
    get() = ep("BUILD_COMMIT_HASH", "buildCommitHash") {
        runCmd("git rev-parse HEAD", "N/A")
    }

val Project.buildTimestamp
    get() = ep("BUILD_TIMESTAMP", "buildTimestamp") {
        // the commit's time, not the clock's: BuildConfig of an unchanged tree stays up to date
        runCmd("git log -1 --format=%ct").toLongOrNull()?.let { (it * 1000).toString() }
            ?: System.currentTimeMillis().toString()
    }

val Project.buildAbiOverride: String?
    get() = epn("BUILD_ABI", "buildABI")

// A test build's <profileable shell="true"> for simpleperf; said aloud, so a leftover BUILD_PROFILEABLE is seen before a release
val Project.buildProfileable: Boolean
    get() = (epn("BUILD_PROFILEABLE", "buildProfileable") == "true").also {
        if (it) logger.warn("buildProfileable: this build is profileable from the shell (a test build's; never a release's)")
    }

val Project.signKeyBase64: String?
    get() = epn("SIGN_KEY_BASE64", "signKeyBase64")

val Project.signKeyFile: String?
    get() = epn("SIGN_KEY_FILE", "signKeyFile")

// the key it was decoded from with the file: a daemon outlives a build, and the key may change
private var signKeyTempFile: Pair<String, File>? = null

/** The release keystore: [signKeyFile], or [signKeyBase64] decoded into a file under build/. */
fun Project.materializeSignKey(): File? {
    signKeyFile?.let {
        val file = File(it)
        if (file.exists()) return file
    }
    @OptIn(ExperimentalEncodingApi::class)
    signKeyBase64?.let {
        signKeyTempFile?.let { (key, file) ->
            if (key == it && file.exists()) return file
            // another key's, or cleaned away: the old keystore goes now, not when the daemon exits
            file.delete()
        }
        val buildDir = layout.buildDirectory.asFile.get()
        buildDir.mkdirs()
        // owner-only (rw------- on POSIX), where File.createTempFile leaves it to the umask
        val file = Files.createTempFile(buildDir.toPath(), "sign-", ".ks").toFile()
        try {
            // Mime: `base64` without -w0 wraps its output in lines
            file.writeBytes(Base64.Mime.decode(it))
            // kept till the daemon exits: deleted as the build ends, it would be gone for a configuration-cached build
            file.deleteOnExit()
            signKeyTempFile = it to file
            return file
        } catch (e: Exception) {
            println(e.localizedMessage ?: e.stackTraceToString())
            file.delete()
        }
    }
    return null
}

val Project.signKeyPwd: String?
    get() = epn("SIGN_KEY_PWD", "signKeyPwd")

val Project.signKeyAlias: String?
    get() = epn("SIGN_KEY_ALIAS", "signKeyAlias")

fun NamedDomainObjectContainer<out ApkSigningConfig>.fromProjectEnv(project: Project): ApkSigningConfig? {
    val keyFile = project.materializeSignKey() ?: return null
    val name = "release"
    return findByName(name) ?: create(name) {
        storeFile = keyFile
        storePassword = project.signKeyPwd
        keyAlias = project.signKeyAlias
        keyPassword = project.signKeyPwd
    }
}

/**
 * This machine's directories by the names a build gives them, since a panic's place and an assert name their source file:
 * tools/rust.sh's `no_paths`, for Gradle. The last that fits is taken, by rustc and by clang.
 */
val Project.builtPathNames: List<String>
    get() {
        val home = System.getProperty("user.home")
        fun place(variable: String, folder: String) = providers.environmentVariable(variable).getOrElse("$home/$folder")
        return listOf(
            "$home=/build",
            "${place("CARGO_HOME", ".cargo")}=/cargo",
            "${place("RUSTUP_HOME", ".rustup")}=/rustup",
            "${rootProject.projectDir.path}=/youmo",
        )
    }
