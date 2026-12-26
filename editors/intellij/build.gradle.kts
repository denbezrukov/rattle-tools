import org.jetbrains.intellij.platform.gradle.TestFrameworkType

plugins {
    kotlin("jvm") version "2.3.20"
    id("org.jetbrains.intellij.platform") version "2.20.1"
}

group = "io.github.denbezrukov"
version = "0.1.0"

repositories {
    mavenCentral()
    intellijPlatform { defaultRepositories() }
}

val ideaHome = providers.gradleProperty("ideaHome").orNull

dependencies {
    intellijPlatform {
        if (ideaHome == null) intellijIdea("2026.1.4") else local(ideaHome)
        testFramework(TestFrameworkType.Platform)
    }
    testImplementation("junit:junit:4.13.2")
}

kotlin { jvmToolchain(21) }

intellijPlatform {
    pluginConfiguration.ideaVersion.sinceBuild = "261.26222.65"
}

tasks.test { useJUnit() }
