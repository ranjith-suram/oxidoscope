import org.jetbrains.intellij.platform.gradle.IntelliJPlatformType
import org.jetbrains.kotlin.gradle.dsl.KotlinVersion

plugins {
    id("org.jetbrains.kotlin.jvm") version "2.4.21"
    id("org.jetbrains.kotlin.plugin.serialization") version "2.4.21"
    id("org.jetbrains.intellij.platform") version "2.20.1"
}

group = providers.gradleProperty("pluginGroup").get()
version = providers.gradleProperty("pluginVersion").get()

kotlin {
    jvmToolchain(21)
    compilerOptions {
        // D6 floor is 2025.3, which bundles Kotlin stdlib 2.2.20: do not call newer stdlib APIs.
        languageVersion = KotlinVersion.KOTLIN_2_2
        apiVersion = KotlinVersion.KOTLIN_2_2
    }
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
        pluginVerifier()
    }
    // The platform bundles kotlinx.serialization (core and json); compile against 1.13.0 but do
    // not ship it, so the plugin runs on the IDE's own copy. Tests therefore exercise that copy.
    compileOnly("org.jetbrains.kotlinx:kotlinx-serialization-json:1.13.0") {
        exclude(group = "org.jetbrains.kotlin", module = "kotlin-stdlib")
    }
    testImplementation(kotlin("test"))
    testImplementation("org.junit.jupiter:junit-jupiter:5.11.4")
    // The IDE's test bootstrap loads JUnit 4 classes even for JUnit Platform runs.
    testImplementation("junit:junit:4.13.2")
    testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

intellijPlatform {
    pluginConfiguration {
        ideaVersion {
            sinceBuild = providers.gradleProperty("pluginSinceBuild")
            untilBuild = provider { null }
        }
    }
    pluginVerification {
        ides {
            // D6 floor and current stable: two IDEs keep the download within a CI runner's disk.
            create(IntelliJPlatformType.IntellijIdeaUltimate, "2025.3")
            create(IntelliJPlatformType.IntellijIdeaUltimate, "2026.3")
        }
    }
}

tasks.test {
    useJUnitPlatform()
}

tasks.runIde {
    systemProperty("oxidoscope.dev", "true")
    systemProperty("idea.trust.all.projects", "true")
    systemProperty("jb.consents.confirmation.enabled", "false")
    systemProperty("jb.privacy.policy.text", "<!--999.999-->")
    // `./gradlew runIde -PrunIdeProject=/path/to/project[:/path/to/file.rs]` opens it right away.
    providers.gradleProperty("runIdeProject").orNull?.let { args(it.split(File.pathSeparator)) }
}

// Ship the shared preview bundle (ui/dist) inside the plugin jar under /ui.
val uiDist = layout.projectDirectory.dir("../../ui/dist")

tasks.processResources {
    val bundle = uiDist.file("oxidoscope.js").asFile
    from(uiDist) { into("ui") }
    doFirst {
        check(bundle.exists()) { "missing $bundle: run `pnpm --filter @oxidoscope/ui build` first" }
    }
}
