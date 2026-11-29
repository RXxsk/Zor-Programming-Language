package dev.vambella.zorstudio.viewmodel

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.vambella.zorstudio.model.*
import dev.vambella.zorstudio.runtime.ZorPreviewRuntime
import dev.vambella.zorstudio.git.GitRepositoryManager
import dev.vambella.zorstudio.git.GitSnapshot
import java.io.File
import dev.vambella.zorstudio.ZorSourceAnalyzer
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.json.JSONObject

class ZorStudioViewModel(app: Application) : AndroidViewModel(app) {
    private val prefs = app.getSharedPreferences("zor_studio_project_v3", 0)
    private val gitManager = GitRepositoryManager(File(app.filesDir, "zor-project"))
    private val _state = MutableStateFlow(loadState())
    val state: StateFlow<StudioUiState> = _state.asStateFlow()
    private val undo = ArrayDeque<String>()
    private val redo = ArrayDeque<String>()

    init {
        if (_state.value.files.isEmpty()) seedProject()
        selectFile(_state.value.activePath)
        refreshGit()
    }

    private fun loadState(): StudioUiState {
        val json = prefs.getString("files", null) ?: return StudioUiState()
        return try {
            val obj = JSONObject(json)
            val files = obj.keys().asSequence().map { path -> ZorFileNode(path, obj.getString(path)) }.toList()
            StudioUiState(
                darkTheme = prefs.getBoolean("dark", true),
                files = files,
                activePath = prefs.getString("active", "src/principal.zor") ?: "src/principal.zor",
                editorText = files.firstOrNull { it.path == (prefs.getString("active", "src/principal.zor") ?: "") }?.content.orEmpty()
            )
        } catch (_: Exception) { StudioUiState() }
    }

    private fun persist() {
        syncProjectToDisk()
        val obj = JSONObject()
        _state.value.files.forEach { obj.put(it.path, it.content) }
        prefs.edit().putString("files", obj.toString())
            .putBoolean("dark", _state.value.darkTheme)
            .putString("active", _state.value.activePath).apply()
    }

    private fun seedProject() {
        val files = listOf(
            ZorFileNode("src/principal.zor", "definir mensaje = \"Hola desde Zor Studio\"\nmostrar mensaje\n"),
            ZorFileNode("src/red_api.zor", "# Ejemplo de integración web\nintentar\n    mostrar \"Configura el módulo de red\"\nsi falla\n    mostrar \"Error de red\"\n"),
            ZorFileNode("ejemplos/concurrencia.zor", "# Ejemplo de concurrencia\nen paralelo\n    hilo primero\n        mostrar \"Hola desde hilo 1\"\n"),
            ZorFileNode("zor.config.json", "{\n  \"name\": \"Proyecto Zor\",\n  \"author\": \"A. Vambella Dev\"\n}"),
            ZorFileNode("README.md", "# Proyecto Zor\n\nProyecto de ejemplo para Zor Studio 3.0.")
        )
        _state.update { it.copy(files = files) }
        persist()
    }

    private fun projectFile(path: String): File {
        val root = File(getApplication<Application>().filesDir, "zor-project").canonicalFile
        val target = File(root, path).canonicalFile
        require(target.toPath().startsWith(root.toPath())) { "Ruta fuera del proyecto." }
        return target
    }

    private fun syncProjectToDisk() {
        runCatching {
            val root = File(getApplication<Application>().filesDir, "zor-project")
            root.mkdirs()
            val expected = _state.value.files.filterNot { it.isDirectory }.map { it.path }.toSet()
            root.walkTopDown().filter { it.isFile && !it.toRelativeString(root).startsWith(".git/") && it.name != ".git" }
                .forEach { file ->
                    val relative = file.toRelativeString(root).replace(File.separatorChar, '/')
                    if (relative !in expected) file.delete()
                }
            _state.value.files.filterNot { it.isDirectory }.forEach { node ->
                val target = projectFile(node.path)
                target.parentFile?.mkdirs()
                target.writeText(node.content, Charsets.UTF_8)
            }
        }.onFailure { appendTerminal("No se pudo sincronizar el proyecto local: ${it.message}", true) }
    }

    private fun readProjectFromDisk(): List<ZorFileNode> {
        val root = File(getApplication<Application>().filesDir, "zor-project")
        if (!root.exists()) return emptyList()
        return root.walkTopDown().filter { file ->
            file.isFile && !file.toRelativeString(root).split(File.separatorChar).contains(".git") &&
                file.length() <= 2L * 1024L * 1024L
        }.mapNotNull { file ->
            runCatching {
                val bytes = file.readBytes()
                if (bytes.any { it == 0.toByte() }) return@runCatching null
                ZorFileNode(file.toRelativeString(root).replace(File.separatorChar, '/'), bytes.toString(Charsets.UTF_8))
            }.getOrNull()
        }.toList().sortedBy { it.path }
    }

    private fun applyGitSnapshot(snapshot: GitSnapshot) {
        _state.update { current ->
            current.copy(
                gitInitialized = snapshot.initialized,
                gitBranch = snapshot.branch,
                gitChanges = snapshot.changes.map { GitChange(it.path, it.status) },
                gitHistory = snapshot.commits.map { GitCommit(it.id, it.shortMessage, it.author, it.timestamp) },
                gitBranches = snapshot.branches,
                gitBusy = false
            )
        }
    }

    fun setGitRemoteUrl(value: String) = _state.update { it.copy(gitRemoteUrl = value) }
    fun setGitCommitMessage(value: String) = _state.update { it.copy(gitCommitMessage = value) }

    fun refreshGit() {
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { gitManager.snapshot() }
                .onSuccess { applyGitSnapshot(it) }
                .onFailure { appendTerminal("Git: ${it.message ?: "no se pudo consultar el repositorio"}", true) }
        }
    }

    fun initializeGit() = runGitAction("Repositorio inicializado") { gitManager.initialize() }

    fun cloneGitRepository() {
        val url = _state.value.gitRemoteUrl
        viewModelScope.launch(Dispatchers.IO) {
            _state.update { it.copy(gitBusy = true) }
            runCatching { gitManager.cloneRepository(url) }
                .onSuccess { snapshot ->
                    val imported = readProjectFromDisk()
                    val active = imported.firstOrNull { it.path.endsWith(".zor", true) } ?: imported.firstOrNull()
                    _state.update { it.copy(files = imported, activePath = active?.path ?: "", editorText = active?.content.orEmpty(), diagnostics = emptyList(), gitRemoteUrl = url) }
                    persist()
                    applyGitSnapshot(snapshot)
                    appendTerminal("Repositorio clonado correctamente desde HTTPS.")
                }
                .onFailure {
                    _state.update { state -> state.copy(gitBusy = false) }
                    appendTerminal("No se pudo clonar: ${it.message ?: "error Git"}", true)
                }
        }
    }

    fun configureGitRemote() = runGitAction("Remoto origin configurado") { gitManager.configureRemote(_state.value.gitRemoteUrl) }
    fun fetchGit() = runGitAction("Fetch completado; se actualizaron las referencias remotas") { gitManager.fetch() }
    fun stageAllGit() = runGitAction("Cambios preparados") { gitManager.stageAll() }
    fun stageGitFile(path: String) = runGitAction("Archivo preparado: $path") { gitManager.stage(path) }
    fun unstageGitFile(path: String) = runGitAction("Archivo retirado del staging: $path") { gitManager.unstage(path) }

    fun commitGit() {
        val message = _state.value.gitCommitMessage
        viewModelScope.launch(Dispatchers.IO) {
            _state.update { it.copy(gitBusy = true) }
            runCatching { gitManager.commit(message) }
                .onSuccess {
                    _state.update { state -> state.copy(gitCommitMessage = "") }
                    applyGitSnapshot(it)
                    appendTerminal("Commit creado: ${it.commits.firstOrNull()?.id?.take(7) ?: "OK"}")
                }
                .onFailure {
                    _state.update { state -> state.copy(gitBusy = false) }
                    appendTerminal("No se pudo crear el commit: ${it.message}", true)
                }
        }
    }

    fun checkoutGitBranch(branch: String) {
        viewModelScope.launch(Dispatchers.IO) {
            _state.update { it.copy(gitBusy = true) }
            runCatching { gitManager.checkout(branch) }
                .onSuccess { snapshot ->
                    val imported = readProjectFromDisk()
                    val active = imported.firstOrNull { it.path == _state.value.activePath }
                        ?: imported.firstOrNull { it.path.endsWith(".zor", true) }
                        ?: imported.firstOrNull()
                    _state.update { it.copy(files = imported, activePath = active?.path ?: "", editorText = active?.content.orEmpty(), diagnostics = emptyList()) }
                    persist()
                    applyGitSnapshot(snapshot)
                    appendTerminal("Rama activa: " + branch)
                }
                .onFailure { error ->
                    _state.update { state -> state.copy(gitBusy = false) }
                    appendTerminal("No se pudo cambiar de rama: " + (error.message ?: "error Git"), true)
                }
        }
    }

    fun showGitDiff(staged: Boolean = false) {
        viewModelScope.launch(Dispatchers.IO) {
            runCatching { gitManager.diff(staged) }
                .onSuccess { diff -> _state.update { it.copy(gitDiff = diff) } }
                .onFailure { appendTerminal("No se pudo obtener el diff: ${it.message}", true) }
        }
    }

    private fun runGitAction(message: String, action: () -> GitSnapshot) {
        viewModelScope.launch(Dispatchers.IO) {
            _state.update { it.copy(gitBusy = true) }
            runCatching(action)
                .onSuccess {
                    applyGitSnapshot(it)
                    appendTerminal(message)
                }
                .onFailure {
                    _state.update { state -> state.copy(gitBusy = false) }
                    appendTerminal("Git: ${it.message ?: "operación fallida"}", true)
                }
        }
    }

    fun setSection(section: StudioSection) = _state.update { it.copy(activeSection = section) }
    fun toggleTheme() { _state.update { it.copy(darkTheme = !it.darkTheme) }; persist() }
    fun setFontSize(size: Int) = _state.update { it.copy(fontSize = size.coerceIn(11, 24)) }
    fun setSearch(value: String) = _state.update { it.copy(search = value) }
    fun showCreateDialog(show: Boolean) = _state.update { it.copy(showNewFileDialog = show, newFileName = if (show) it.newFileName else "") }
    fun setNewFileName(value: String) = _state.update { it.copy(newFileName = value) }

    fun createFile() {
        val raw = _state.value.newFileName.trim().removePrefix("/")
        if (raw.isBlank()) return
        val path = (if (raw.contains('/')) raw else "src/$raw").let { if (it.endsWith(".zor")) it else "$it.zor" }
        if (_state.value.files.any { it.path == path }) {
            appendTerminal("Ya existe un archivo con esa ruta.", true)
            return
        }
        _state.update { it.copy(files = it.files + ZorFileNode(path, ""), activePath = path, editorText = "", diagnostics = emptyList(), showNewFileDialog = false, newFileName = "") }
        persist()
    }

    fun importFile(fileName: String, content: String) {
        val safeName = fileName.substringAfterLast('/').substringAfterLast('\\').trim()
            .trim('.')
            .ifBlank { "importado" }
        val dot = safeName.lastIndexOf('.')
        val base = if (dot > 0) safeName.substring(0, dot) else safeName
        val extension = if (dot > 0) safeName.substring(dot) else ".zor"
        val normalizedName = if (dot > 0) safeName else "$safeName$extension"
        val directory = "src"
        val existing = _state.value.files.map { it.path }.toSet()
        var candidate = "$directory/$normalizedName"
        var suffix = 2
        while (candidate in existing) {
            candidate = "$directory/$base ($suffix)$extension"
            suffix++
        }
        _state.update {
            it.copy(
                files = it.files + ZorFileNode(candidate, content),
                activePath = candidate,
                editorText = content,
                diagnostics = emptyList()
            )
        }
        undo.clear()
        redo.clear()
        persist()
        appendTerminal("Archivo importado: $candidate")
    }

    fun deleteFile(path: String) {
        val current = _state.value
        val target = current.files.firstOrNull { it.path == path && !it.isDirectory } ?: return
        if (current.files.count { !it.isDirectory } <= 1) {
            appendTerminal("No se puede eliminar el último archivo del proyecto.", true)
            return
        }
        val remaining = current.files.filterNot { it.path == target.path }
        val nextActive = if (current.activePath == target.path) {
            remaining.firstOrNull { !it.isDirectory }?.path.orEmpty()
        } else current.activePath
        val nextContent = remaining.firstOrNull { it.path == nextActive }?.content.orEmpty()
        _state.update {
            it.copy(
                files = remaining,
                activePath = nextActive,
                editorText = if (current.activePath == target.path) nextContent else it.editorText,
                diagnostics = if (current.activePath == target.path) emptyList() else it.diagnostics
            )
        }
        if (current.activePath == target.path) {
            undo.clear()
            redo.clear()
        }
        persist()
        appendTerminal("Archivo eliminado: $path")
    }

    fun reportExplorerError(message: String) {
        appendTerminal(message, true)
    }

    fun selectFile(path: String) {
        val file = _state.value.files.firstOrNull { it.path == path && !it.isDirectory } ?: return
        _state.update { it.copy(activePath = path, editorText = file.content, diagnostics = emptyList()) }
        persist()
    }

    fun updateEditor(value: String) {
        val current = _state.value
        if (value != current.editorText) {
            undo.addLast(current.editorText)
            if (undo.size > 80) undo.removeFirst()
            redo.clear()
        }
        _state.update { state -> state.copy(editorText = value, diagnostics = emptyList(), files = state.files.map { if (it.path == state.activePath) it.copy(content = value) else it }) }
        persist()
    }

    fun undo() {
        if (undo.isEmpty()) return
        redo.addLast(_state.value.editorText)
        val value = undo.removeLast()
        updateWithoutHistory(value)
    }
    fun redo() {
        if (redo.isEmpty()) return
        undo.addLast(_state.value.editorText)
        val value = redo.removeLast()
        updateWithoutHistory(value)
    }
    private fun updateWithoutHistory(value: String) {
        _state.update { s -> s.copy(editorText = value, diagnostics = emptyList(), files = s.files.map { if (it.path == s.activePath) it.copy(content = value) else it }) }
        persist()
    }

    fun analyze() {
        val result = ZorSourceAnalyzer.analyze(_state.value.editorText)
        val issues = result.diagnostics.map { it.toString() }
        val panelMessages = if (result.successful) listOf("OK: Análisis correcto · " + result.symbolCount + " símbolo(s).") else issues
        _state.update { it.copy(diagnostics = panelMessages) }
        val summary = if (result.successful) {
            "Análisis Zor v0.1 correcto: " + result.symbolCount + " símbolo(s). No ejecuta ni genera código nativo."
        } else {
            "Análisis Zor v0.1: " + issues.size + " diagnóstico(s)."
        }
        appendTerminal(summary, issues.isNotEmpty())
        issues.forEach { appendTerminal(it, true) }
    }

    fun executePreview() {
        val source = _state.value.editorText
        _state.update { it.copy(isRunning = true, activeSection = StudioSection.TERMINAL) }
        viewModelScope.launch(Dispatchers.Default) {
            val result = ZorPreviewRuntime().execute(source)
            _state.update { s ->
                s.copy(isRunning = false, terminal = s.terminal + listOf(TerminalLine("> Ejecutar · simulador experimental")) +
                    result.output.map { TerminalLine(it) } + result.errors.map { TerminalLine(it, true) })
            }
        }
    }

    fun runCommand(command: String) {
        val trimmed = command.trim()
        if (trimmed.isEmpty()) return
        appendTerminal("$ $trimmed")
        when {
            trimmed == "clear" -> _state.update { it.copy(terminal = emptyList()) }
            trimmed == "help" || trimmed == "ayuda" ->
                appendTerminal("Comandos: ayuda, clear, pwd, ls, zorc --version, zorc analizar, zorc nuevo, zorc ejecutar, git status, git init, git fetch, git add ., git commit -m \"mensaje\", git log, git diff")
            trimmed == "pwd" -> appendTerminal("/data/user/0/dev.vambella.zorstudio/files/zor-project")
            trimmed == "ls" -> _state.value.files.forEach { appendTerminal(it.path) }
            trimmed == "zorc --version" -> appendTerminal("Zor Android Analyzer v0.1 · zorc nativo aún no integrado")
            trimmed == "zorc nuevo" -> appendTerminal("Usa Explorador → Nuevo archivo para crear un documento.")
            trimmed == "zorc analizar" -> analyze()
            trimmed == "zorc compilar" || trimmed == "zorc ejecutar" ->
                appendTerminal("El compilador nativo zorc todavía no está integrado. Usa Ejecutar · Preview para el simulador experimental.", true)
            trimmed == "git status" -> refreshGit()
            trimmed == "git init" -> initializeGit()
            trimmed == "git fetch" -> fetchGit()
            trimmed == "git add ." -> stageAllGit()
            trimmed == "git log" -> { refreshGit(); _state.update { it.copy(activeSection = StudioSection.GIT) } }
            trimmed == "git diff" -> showGitDiff(false)
            trimmed == "git diff --cached" -> showGitDiff(true)
            trimmed.startsWith("git commit -m ") -> {
                val message = trimmed.removePrefix("git commit -m ").trim().removeSurrounding("\"")
                setGitCommitMessage(message)
                commitGit()
            }
            trimmed.startsWith("git checkout ") -> checkoutGitBranch(trimmed.removePrefix("git checkout ").trim())
            trimmed.startsWith("git clone ") -> {
                setGitRemoteUrl(trimmed.removePrefix("git clone ").trim())
                cloneGitRepository()
            }
            else -> appendTerminal("Comando no reconocido o no compatible. Escribe ayuda.", true)
        }
    }

    private fun appendTerminal(text: String, error: Boolean = false) =
        _state.update { it.copy(terminal = (it.terminal + TerminalLine(text, error)).takeLast(300)) }

    fun gitChanges(): List<GitChange> = _state.value.files.map { GitChange(it.path, "Almacenamiento local · sin Git conectado") }
}
