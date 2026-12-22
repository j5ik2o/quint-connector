// SPDX-License-Identifier: Apache-2.0 OR MIT
description = "Replay Quint traces against a Java implementation from a JUnit test."

dependencies {
  api(project(":"))
  // The quint-connector program. QuintReplay looks for it on the class path.
  runtimeOnly(project(":quint-connector-cli"))
  // The exception types that JUnit and IDEs understand. Nothing else of JUnit is needed.
  api("org.opentest4j:opentest4j:1.3.0")
  testImplementation(testFixtures(project(":")))
}

tasks.processResources {
  val version = project.version.toString()
  inputs.property("version", version)
  filesMatching("**/version.properties") { expand("version" to version) }
}

val repository = layout.projectDirectory.dir("../../..")
val connector =
  providers.environmentVariable("QUINT_CONNECTOR_CLI").orElse(
    providers.systemProperty("os.name").map { os ->
      val suffix = if (os.startsWith("Windows")) ".exe" else ""
      repository.file("target/debug/quint-connector$suffix").asFile.path
    }
  )

tasks.withType<Test>().configureEach {
  // A task output is reused when no input changed, so everything that the tests read is an input.
  inputs.files(connector).withPathSensitivity(PathSensitivity.NONE)
  inputs.dir(repository.dir("spec")).withPathSensitivity(PathSensitivity.RELATIVE)
  systemProperty("conformance", repository.dir("spec/conformance").asFile.path)
  environment("QUINT_CONNECTOR_CLI", connector.get())
}

tasks.test {
  useJUnitPlatform { excludeTags("quint") }
}

tasks.register<Test>("quintTest") {
  description = "Runs the tests that need Quint on PATH."
  group = "verification"
  testClassesDirs = sourceSets.test.get().output.classesDirs
  classpath = sourceSets.test.get().runtimeClasspath
  useJUnitPlatform { includeTags("quint") }
}
