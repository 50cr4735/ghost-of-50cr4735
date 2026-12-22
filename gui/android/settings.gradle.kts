pluginManagement {
    repositories { google(); mavenCentral(); gradlePluginPortal() }
}
dependencyResolutionManagement {
    repositoriesMode.set(RepositoriesMode.FAIL_ON_PROJECT_REPOS)
    repositories { google(); mavenCentral() }
}
rootProject.name = "gos"
include(":app")
// Tauri'nin Android kitaplığı: derle.sh, Cargo'nun kullandığı sürümün kaynağını buraya kopyalar.
include(":tauri-android")
