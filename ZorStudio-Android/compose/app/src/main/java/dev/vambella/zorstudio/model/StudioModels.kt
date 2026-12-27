package dev.vambella.zorstudio.model

data class ZorFileNode(
    val path: String,
    val content: String,
    val isDirectory: Boolean = false
) {
    val name: String get() = path.substringAfterLast('/')
}

data class ZorTab(val path: String, val dirty: Boolean = false)
data class TerminalLine(val text: String, val error: Boolean = false)
data class GitChange(val path: String, val status: String)

data class StudioUiState(
    val darkTheme: Boolean = true,
    val activeSection: StudioSection = StudioSection.HOME,
    val files: List<ZorFileNode> = emptyList(),
    val activePath: String = "src/principal.zor",
    val editorText: String = "",
    val search: String = "",
    val terminal: List<TerminalLine> = emptyList(),
    val diagnostics: List<String> = emptyList(),
    val fontSize: Int = 13,
    val showNewFileDialog: Boolean = false,
    val newFileName: String = "",
    val isRunning: Boolean = false
)

enum class StudioSection(val label: String) {
    HOME("Inicio"), EXPLORER("Archivos"), CODE("Editor"),
    TERMINAL("Terminal"), MORE("Más"), AI("IA"), GIT("Git"),
    SEARCH("Buscar"), VERSIONS("Versiones"), PREVIEW("Vista previa"),
    SNIPPETS("Snippets"), EXTENSIONS("Extensiones"), THEMES("Temas"), SETTINGS("Ajustes")
}
