plugins {
    id("org.jetbrains.kotlin.jvm") version "2.4.21"
    id("org.jetbrains.intellij.platform") version "2.20.1"
}

group = providers.gradleProperty("pluginGroup").get()
version = providers.gradleProperty("pluginVersion").get()

kotlin {
    jvmToolchain(21)
}

repositories {
    mavenCentral()
    intellijPlatform {
        defaultRepositories()
    }
}

dependencies {
    intellijPlatform {
        create("IU", providers.gradleProperty("platformVersion"))
    }
}

intellijPlatform {
    pluginConfiguration {
        ideaVersion {
            sinceBuild = providers.gradleProperty("pluginSinceBuild")
            untilBuild = provider { null }
        }
    }
}

// Ship the shared preview bundle (ui/dist) inside the plugin jar under /ui.
val uiDist = layout.projectDirectory.dir("../../ui/dist")

tasks.processResources {
    from(uiDist) { into("ui") }
    doFirst {
        check(uiDist.asFile.resolve("oxidoscope.js").exists()) {
            "missing ${uiDist.asFile}: run `pnpm --filter @oxidoscope/ui build` first"
        }
    }
}
