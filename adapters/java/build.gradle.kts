// SPDX-License-Identifier: Apache-2.0 OR MIT
plugins {
  `java-library`
  `java-test-fixtures`
  `maven-publish`
}

description = "Write a driver that quint-connector replays Quint traces against."

allprojects {
  group = "io.github.j5ik2o"
  version = "0.1.0"

  repositories {
    mavenCentral()
  }
}

subprojects {
  apply(plugin = "java-library")
  apply(plugin = "maven-publish")
}

allprojects {
  dependencies {
    "testImplementation"(platform("org.junit:junit-bom:5.14.5"))
    "testImplementation"("org.junit.jupiter:junit-jupiter")
    "testRuntimeOnly"("org.junit.platform:junit-platform-launcher")
  }

  extensions.configure<JavaPluginExtension> {
    withSourcesJar()
    withJavadocJar()
  }

  extensions.configure<PublishingExtension> {
    // Only a directory. RELEASING.md describes how its content gets to Maven Central.
    repositories.maven(rootProject.layout.buildDirectory.dir("repository")) { name = "directory" }
    publications.create<MavenPublication>("maven") {
      from(components["java"])
      pom {
        name = project.name
        description = provider { project.description }
        url = "https://github.com/j5ik2o/quint-connector"
        licenses {
          license {
            name = "Apache-2.0"
            url = "https://www.apache.org/licenses/LICENSE-2.0.txt"
          }
          license {
            name = "MIT"
            url = "https://opensource.org/license/mit"
          }
        }
        developers {
          developer {
            id = "j5ik2o"
            name = "Junichi Kato"
            url = "https://github.com/j5ik2o"
          }
        }
        scm {
          connection = "scm:git:https://github.com/j5ik2o/quint-connector.git"
          developerConnection = "scm:git:ssh://git@github.com/j5ik2o/quint-connector.git"
          url = "https://github.com/j5ik2o/quint-connector"
        }
      }
    }
  }

  tasks.withType<Jar>().configureEach {
    from(rootProject.files("../../LICENSE-APACHE", "../../LICENSE-MIT")) { into("META-INF") }
  }

  tasks.withType<JavaCompile>().configureEach {
    options.release = 17
    options.encoding = "UTF-8"
    options.compilerArgs.addAll(listOf("-Xlint:all", "-Werror"))
  }

  tasks.withType<Javadoc>().configureEach {
    (options as StandardJavadocDocletOptions).apply {
      addBooleanOption("Xdoclint:all,-missing", true)
      addBooleanOption("Werror", true)
    }
  }

  tasks.named("check") {
    dependsOn(tasks.named("javadoc"))
  }

  tasks.withType<Test>().configureEach {
    useJUnitPlatform()
    systemProperty("junit.jupiter.execution.parallel.enabled", "true")
    systemProperty("junit.jupiter.execution.parallel.mode.default", "concurrent")
    // Every JVM logs a line when it starts, also the drivers. It must not get between the replies.
    val inherited = providers.environmentVariable("JAVA_TOOL_OPTIONS").map { "$it " }.orElse("")
    environment("JAVA_TOOL_OPTIONS", inherited.get() + "-Xlog:gc")
    testLogging {
      exceptionFormat = org.gradle.api.tasks.testing.logging.TestExceptionFormat.FULL
    }
  }
}

tasks.test {
  // The tests take the example exchanges and the config of the suites from the specification.
  val spec = layout.projectDirectory.dir("../../spec")
  inputs.dir(spec).withPathSensitivity(PathSensitivity.RELATIVE)
  systemProperty("sidecarProtocol", spec.file("sidecar-protocol.md").asFile.path)
}

// The conformance drivers are for the tests of this project, not for users.
(components["java"] as AdhocComponentWithVariants).apply {
  listOf("testFixturesApiElements", "testFixturesRuntimeElements", "testFixturesSourcesElements").forEach { name ->
    configurations.findByName(name)?.let { withVariantsFromConfiguration(it) { skip() } }
  }
}
