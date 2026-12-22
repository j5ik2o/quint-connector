// SPDX-License-Identifier: Apache-2.0 OR MIT
plugins {
  `java-library`
}

group = "io.github.j5ik2o"
version = "0.1.0"

repositories {
  mavenCentral()
}

dependencies {
  testImplementation(platform("org.junit:junit-bom:5.14.5"))
  testImplementation("org.junit.jupiter:junit-jupiter")
  testRuntimeOnly("org.junit.platform:junit-platform-launcher")
}

java {
  withSourcesJar()
}

tasks.withType<JavaCompile>().configureEach {
  options.release = 17
  options.encoding = "UTF-8"
  options.compilerArgs.addAll(listOf("-Xlint:all", "-Werror"))
}

tasks.javadoc {
  (options as StandardJavadocDocletOptions).apply {
    addBooleanOption("Xdoclint:all,-missing", true)
    addBooleanOption("Werror", true)
  }
}

tasks.check {
  dependsOn(tasks.javadoc)
}

tasks.test {
  useJUnitPlatform()
  systemProperty("junit.jupiter.execution.parallel.enabled", "true")
  systemProperty("junit.jupiter.execution.parallel.mode.default", "concurrent")
  // The tests take the example exchanges from the protocol document.
  val protocol = layout.projectDirectory.file("../../spec/sidecar-protocol.md")
  inputs.file(protocol).withPathSensitivity(PathSensitivity.NONE)
  systemProperty("sidecarProtocol", protocol.asFile.path)
}
