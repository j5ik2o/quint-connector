// SPDX-License-Identifier: Apache-2.0 OR MIT
plugins {
  java
}

repositories {
  mavenCentral()
}

// The inventory itself needs nothing from quint-connector. Only the test does.
dependencies {
  testImplementation("io.github.j5ik2o:quint-connector-junit:0.1.0")
  testImplementation(platform("org.junit:junit-bom:5.14.5"))
  testImplementation("org.junit.jupiter:junit-jupiter")
  testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
  options.release = 17
  options.encoding = "UTF-8"
}

tasks.test {
  useJUnitPlatform()
  // Gradle skips a test task when no input changed. These traces are outside the project, so
  // without this line a changed trace would not be replayed.
  inputs.dir("../inventory/traces")
  testLogging {
    exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
  }
}
