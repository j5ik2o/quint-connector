// SPDX-License-Identifier: Apache-2.0 OR MIT
plugins {
  java
}

// run.sh sets both variables.
val packages = providers.environmentVariable("QUINT_CONNECTOR_PACKAGES").get()
val version = providers.environmentVariable("QUINT_CONNECTOR_VERSION").get()

repositories {
  mavenCentral()
  // Never takes our packages from Maven Central.
  exclusiveContent {
    forRepository { maven(uri("$packages/maven")) }
    filter { includeGroup("io.github.j5ik2o") }
  }
}

dependencies {
  testImplementation("io.github.j5ik2o:quint-connector-junit:$version")
  testImplementation(platform("org.junit:junit-bom:5.14.5"))
  testImplementation("org.junit.jupiter:junit-jupiter")
  testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.test {
  useJUnitPlatform()
  testLogging {
    events("passed")
    exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
  }
}
