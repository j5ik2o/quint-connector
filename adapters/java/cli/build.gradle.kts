// SPDX-License-Identifier: Apache-2.0 OR MIT
description = "The quint-connector program for Linux, macOS, and Windows, for use by quint-connector-junit."

// The directory "bundle" that release/pack.sh writes. Without it the jar holds no program, and
// QuintReplay needs one from QUINT_CONNECTOR_CLI or PATH.
val bundle = providers.gradleProperty("quintConnectorBundle")

tasks.jar {
  into("META-INF") {
    from(bundle.map { listOf("$it/licenses") }.orElse(emptyList())) {
      exclude("LICENSE-*") // Every jar already has them.
    }
  }
  into("META-INF/quint-connector") {
    from(bundle.map { listOf("$it/programs") }.orElse(emptyList()))
  }
}

// Maven Central wants these two jars, but there is no Java code.
listOf("sourcesJar", "javadocJar").forEach { name ->
  tasks.named<Jar>(name) { from("README.md") }
}

tasks.withType<PublishToMavenRepository>().configureEach {
  val hasBundle = bundle.isPresent
  doFirst { check(hasBundle) { "Set -PquintConnectorBundle, or the package has no program. See RELEASING.md." } }
}
