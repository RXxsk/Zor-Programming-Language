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
data class GitCommit(val id: String, val message: String, val author: String, val timestamp: Long)

data class StudioUiState(
    val darkTheme: Boolean = true,
    val activeSection: StudioSection = StudioSection.EXPLORER,
    val files: List<ZorFileNode> = emptyList(),
    val activePath: String = "src/principal.zor",
    val editorText: String = "",
    val search: String = "",
    val terminal: List<TerminalLine> = emptyList(),
    val diagnostics: List<String> = emptyList(),
    val fontSize: Int = 14,
    val showNewFileDialog: Boolean = false,
    val newFileName: String = "",
    val isRunning: Boolean = false,
    val gitInitialized: Boolean = false,
    val gitBranch: String = "",
    val gitChanges: List<GitChange> = emptyList(),
    val gitHistory: List<GitCommit> = emptyList(),
    val gitBranches: List<String> = emptyList(),
    val gitRemoteBranches: List<String> = emptyList(),
    val gitNewBranchName: String = "",
    val gitUsername: String = "",
    val gitToken: String = "",
    val gitCredentialsSaved: Boolean = false,
    val gitRemoteUrl: String = "",
    val gitCommitMessage: String = "",
    val gitBusy: Boolean = false,
    val gitDiff: String = ""
)

enum class StudioSection(val label: String) {
    EXPLORER("Explorador"), CODE("Código"),
    TERMINAL("Terminal"), GIT("Git"), MORE("Más")
}
