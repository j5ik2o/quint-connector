// SPDX-License-Identifier: Apache-2.0 OR MIT
plugins {
  java
}

repositories {
  mavenCentral()
}

// The server needs nothing from quint-connector. Only the test does.
dependencies {
  implementation("tools.jackson.core:jackson-databind:3.1.8")
  testImplementation("io.github.j5ik2o:quint-connector-junit:0.1.0")
  testImplementation("com.networknt:json-schema-validator:3.0.9")
  testImplementation(platform("org.junit:junit-bom:5.14.5"))
  testImplementation("org.junit.jupiter:junit-jupiter")
  testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

tasks.withType<JavaCompile>().configureEach {
  options.release = 17
  options.encoding = "UTF-8"
}

// CMake decides what to compile again, so these two tasks always run.
val deviceBuild = layout.buildDirectory.dir("device").get().asFile.path

val configureDevice = tasks.register<Exec>("configureDevice") {
  commandLine("cmake", "-S", "device", "-B", deviceBuild, "-DCMAKE_BUILD_TYPE=Release")
}

val buildDevice = tasks.register<Exec>("buildDevice") {
  dependsOn(configureDevice)
  commandLine("cmake", "--build", deviceBuild, "--config", "Release")
}

tasks.test {
  dependsOn(buildDevice)
  systemProperty("meter.simulator", "$deviceBuild/meter_simulator")
  useJUnitPlatform()
  // Gradle does not know that the test starts the quint-connector program, so it must always run
  // the test.
  doNotTrackState("The replay starts a program from outside the project.")
  testLogging {
    exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
  }
}
