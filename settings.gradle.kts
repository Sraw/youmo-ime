pluginManagement {
    includeBuild("build-logic")
    repositories {
        gradlePluginPortal()
        google()
        mavenCentral()
    }
}

@Suppress("UnstableApiUsage")
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories {
        google()
        mavenCentral()
    }
}

rootProject.name = "youmo-ime"

include(":lib:ime-core")
include(":lib:keyboard-scene")
include(":lib:ime-eval")
// the Rust engine's bindings, in every build: they need cargo
if (providers.gradleProperty("youmo.rustEngine").isPresent) throw GradleException("youmo.rustEngine is gone: every build runs the Rust engine")
include(":lib:engine-binding")
include(":lib:ime-dict-tool")
include(":lib:sherpa-onnx")
include(":lib:handwriting")
include(":lib:funasr")
include(":textpack")
include(":codegen")
include(":app")
include(":testbed")
