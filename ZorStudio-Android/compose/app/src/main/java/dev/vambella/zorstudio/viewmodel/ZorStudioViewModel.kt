package dev.vambella.zorstudio.viewmodel

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.vambella.zorstudio.model.*
import dev.vambella.zorstudio.runtime.NativeZorEngine
import kotlinx.coroutines.Dispatchers
import kotlinx.coroutines.flow.MutableStateFlow
import kotlinx.coroutines.flow.StateFlow
import kotlinx.coroutines.flow.asStateFlow
import kotlinx.coroutines.flow.update
import kotlinx.coroutines.launch
import org.json.JSONObject

class ZorStudioViewModel(app: Application) : AndroidViewModel(app) {
    private val prefs = app.getSharedPreferences("zor_studio_project_v3", 0)
    private val _state = MutableStateFlow(loadState())
    val state: StateFlow<StudioUiState> = _state.asStateFlow()
    private val undo = ArrayDeque<String>()
    private val redo = ArrayDeque<String>()

    init {
        if (_state.value.files.isEmpty()) seedProject()
        selectFile(_state.value.activePath)
    }

    private fun loadState(): StudioUiState {
        val json = prefs.getString("files", null) ?: return StudioUiState(
            darkTheme = prefs.getBoolean("dark", true),
            fontSize = prefs.getInt("font_size", 13)
        )
        return try {
            val obj = JSONObject(json)
            val files = obj.keys().asSequence().map { path -> ZorFileNode(path, obj.getString(path)) }.toList()
            StudioUiState(
                darkTheme = prefs.getBoolean("dark", true),
                fontSize = prefs.getInt("font_size", 13),
                files = files,
                activePath = prefs.getString("active", "src/principal.zor") ?: "src/principal.zor",
                editorText = files.firstOrNull { it.path == (prefs.getString("active", "src/principal.zor") ?: "") }?.content.orEmpty()
            )
        } catch (_: Exception) { StudioUiState() }
    }

    private fun persist() {
        val obj = JSONObject()
        _state.value.files.forEach { obj.put(it.path, it.content) }
        prefs.edit().putString("files", obj.toString())
            .putBoolean("dark", _state.value.darkTheme)
            .putInt("font_size", _state.value.fontSize)
            .putString("active", _state.value.activePath).apply()
    }

    private fun seedProject() {
        val files = listOf(
            ZorFileNode("src/principal.zor", "# Proyecto inicial Zor\ndefinir mensaje = \"Hola desde Zor Studio\"\nmostrar mensaje\n"),
            ZorFileNode("src/red_api.zor", "# Ejemplo de integración web\nintentar\n    mostrar \"Configura el módulo de red\"\nsi falla\n    mostrar \"Error de red\"\n"),
            ZorFileNode("ejemplos/concurrencia.zor", "# Ejemplo de concurrencia\nen paralelo\n    hilo primero\n        mostrar \"Hola desde hilo 1\"\n"),
            ZorFileNode("zor.config.json", "{\n  \"name\": \"Proyecto Zor\",\n  \"author\": \"A. Vambella Dev\"\n}"),
            ZorFileNode("README.md", "# Proyecto Zor\n\nProyecto de ejemplo para Zor Studio 3.0.")
        )
        _state.update { it.copy(files = files) }
        persist()
    }

    fun setSection(section: StudioSection) = _state.update { it.copy(activeSection = section) }
    fun toggleTheme() { _state.update { it.copy(darkTheme = !it.darkTheme) }; persist() }
    fun setFontSize(size: Int) {
        _state.update { it.copy(fontSize = size.coerceIn(10, 22)) }
        persist()
    }
    fun setSearch(value: String) = _state.update { it.copy(search = value) }
    fun showCreateDialog(show: Boolean) = _state.update { it.copy(showNewFileDialog = show, newFileName = if (show) it.newFileName else "") }
    fun setNewFileName(value: String) = _state.update { it.copy(newFileName = value) }

    fun createFile() {
        val raw = _state.value.newFileName.trim().removePrefix("/")
        if (raw.isBlank()) return
        val path = (if (raw.contains('/')) raw else "src/$raw").let { candidate -> if (candidate.substringAfterLast('/').contains('.')) candidate else "$candidate.zor" }
        if (_state.value.files.any { it.path == path }) {
            appendTerminal("Ya existe un archivo con esa ruta.", true)
            return
        }
        _state.update { it.copy(files = it.files + ZorFileNode(path, ""), activePath = path, editorText = "", showNewFileDialog = false, newFileName = "") }
        persist()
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
        _state.update { state -> state.copy(editorText = value, files = state.files.map { if (it.path == state.activePath) it.copy(content = value) else it }) }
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
        _state.update { s -> s.copy(editorText = value, files = s.files.map { if (it.path == s.activePath) it.copy(content = value) else it }) }
        persist()
    }

    fun analyze() {
        val source = _state.value.editorText
        _state.update { it.copy(isRunning = true, activeSection = StudioSection.TERMINAL) }
        viewModelScope.launch(Dispatchers.Default) {
            val response = NativeZorEngine.analyze(source)
            val falloMotor = response.startsWith("ERROR:")
            val issues = when {
                falloMotor -> listOf(response.removePrefix("ERROR:"))
                response.isBlank() -> emptyList()
                else -> response.lines().filter { it.isNotBlank() }
            }
            _state.update { state ->
                val encabezado = if (issues.isEmpty()) {
                    TerminalLine("Análisis oficial de Zor: sin diagnósticos.")
                } else {
                    TerminalLine("Análisis oficial de Zor: ${issues.size} diagnóstico(s).", falloMotor)
                }
                state.copy(
                    isRunning = false,
                    diagnostics = issues,
                    terminal = (state.terminal + encabezado + issues.map { TerminalLine(it, falloMotor) }).takeLast(300)
                )
            }
        }
    }

    fun executePreview() {
        val source = _state.value.editorText
        _state.update { it.copy(isRunning = true, activeSection = StudioSection.TERMINAL) }
        viewModelScope.launch(Dispatchers.Default) {
            val result = NativeZorEngine.execute(source)
            _state.update { s ->
                s.copy(
                    isRunning = false,
                    terminal = (s.terminal + listOf(TerminalLine("> zorc ejecutar · runtime oficial")) +
                        result.output.lineSequence().filter { it.isNotEmpty() }.map { TerminalLine(it) } +
                        listOfNotNull(result.error?.let { TerminalLine(it, true) })).takeLast(300)
                )
            }
        }
    }

    private fun compileCurrentToRust() {
        val source = _state.value.editorText
        _state.update { it.copy(isRunning = true, activeSection = StudioSection.TERMINAL) }
        viewModelScope.launch(Dispatchers.Default) {
            val result = NativeZorEngine.compileToRust(source)
            _state.update { s ->
                val lines = when {
                    result.isSuccess -> {
                        val code = result.getOrThrow()
                        listOf(TerminalLine("Backend oficial: Rust seguro generado (${code.length} caracteres).")) +
                            code.lineSequence().take(160).map { TerminalLine(it) } +
                            if (code.lineSequence().count() > 160) listOf(TerminalLine("… salida truncada en la terminal; el backend generó el contenido completo.")) else emptyList()
                    }
                    else -> listOf(TerminalLine(result.exceptionOrNull()?.message ?: "Falló la generación de Rust.", true))
                }
                s.copy(isRunning = false, terminal = (s.terminal + TerminalLine("> zorc compilar") + lines).takeLast(300))
            }
        }
    }

    fun runCommand(command: String) {
        val trimmed = command.trim()
        if (trimmed.isEmpty()) return
        val parts = trimmed.split(Regex("\\s+"), limit = 2)
        val verb = parts.first()
        val argument = parts.getOrNull(1).orEmpty().trim()
        when {
            trimmed == "clear" -> _state.update { it.copy(terminal = emptyList()) }
            trimmed == "zorc --version" -> appendTerminal("$ $trimmed\n${NativeZorEngine.version()}", !NativeZorEngine.isAvailable())
            trimmed == "zorc analizar" -> { appendTerminal("$ $trimmed"); analyze() }
            trimmed == "zorc compilar" -> compileCurrentToRust()
            trimmed == "zorc ejecutar" -> executePreview()
            trimmed == "zorc nuevo" -> appendTerminal("$ $trimmed\nUsa Explorador → Nuevo archivo para crear un documento.")
            trimmed == "help" || trimmed == "ayuda" -> appendTerminal("$ $trimmed\nComandos: ls, cat, touch, open, rm, run archivo.js|archivo.html|archivo.zor, clear, zorc --version, zorc analizar, zorc compilar, zorc ejecutar")
            verb == "ls" -> appendTerminal("$ $trimmed\n" + _state.value.files.joinToString("  ") { it.path })
            verb == "cat" -> {
                val file = _state.value.files.firstOrNull { it.path == argument }
                appendTerminal("$ $trimmed\n" + (file?.content ?: "No existe: $argument"), file == null)
            }
            verb == "touch" -> {
                val path = if (argument.contains('/')) argument else "src/$argument"
                if (argument.isBlank()) appendTerminal("Indica un nombre de archivo.", true)
                else if (_state.value.files.any { it.path == path }) appendTerminal("Ya existe: $path", true)
                else {
                    _state.update { it.copy(files = it.files + ZorFileNode(path, "")) }
                    persist()
                    appendTerminal("Creado: $path")
                }
            }
            verb == "open" -> {
                val file = _state.value.files.firstOrNull { it.path == argument }
                if (file == null) appendTerminal("No existe: $argument", true)
                else {
                    _state.update { it.copy(activePath = file.path, editorText = file.content, activeSection = StudioSection.CODE) }
                    persist()
                }
            }
            verb == "rm" -> {
                if (_state.value.files.none { it.path == argument }) appendTerminal("No existe: $argument", true)
                else deleteFile(argument)
            }
            verb == "run" -> {
                val file = _state.value.files.firstOrNull { it.path == argument }
                if (file == null) appendTerminal("No existe: $argument", true)
                else if (file.path.endsWith(".zor")) {
                    _state.update { it.copy(activePath = file.path, editorText = file.content) }
                    executePreview()
                } else appendTerminal("El runtime local de esta terminal ejecuta programas .zor.", true)
            }
            else -> appendTerminal("$ $trimmed\nComando no reconocido. Escribe help.", true)
        }
    }

    fun createFileWithContent(name: String, content: String) {
        val raw = name.trim().removePrefix("/")
        if (raw.isBlank()) return
        val path = (if (raw.contains('/')) raw else "src/$raw")
        val normalized = if (path.substringAfterLast('/').contains('.')) path else "$path.zor"
        if (_state.value.files.any { it.path == normalized }) {
            appendTerminal("Ya existe un archivo con esa ruta.", true)
            return
        }
        _state.update { it.copy(files = it.files + ZorFileNode(normalized, content), activePath = normalized, editorText = content) }
        persist()
    }

    fun restoreFiles(files: List<ZorFileNode>) {
        _state.update { it.copy(files = files, activePath = files.firstOrNull()?.path.orEmpty(), editorText = files.firstOrNull()?.content.orEmpty()) }
        persist()
    }

    fun resetProject() {
        undo.clear()
        redo.clear()
        prefs.edit().clear().apply()
        _state.value = StudioUiState(darkTheme = true, fontSize = 13)
        seedProject()
        selectFile("src/principal.zor")
        setSection(StudioSection.HOME)
    }

    fun addPreviewConsoleMessage(text: String, error: Boolean = false) = appendTerminal(text, error)

    private fun appendTerminal(text: String, error: Boolean = false) =
        _state.update { it.copy(terminal = (it.terminal + TerminalLine(text, error)).takeLast(300)) }

    fun deleteFile(path: String) {
        val remaining = _state.value.files.filterNot { it.path == path }
        val nextPath = if (_state.value.activePath == path) remaining.firstOrNull()?.path.orEmpty() else _state.value.activePath
        _state.update { it.copy(files = remaining, activePath = nextPath, editorText = remaining.firstOrNull { file -> file.path == nextPath }?.content.orEmpty()) }
        persist()
    }

    fun replaceInFiles(query: String, replacement: String) {
        if (query.isEmpty()) return
        _state.update { current ->
            current.copy(files = current.files.map { file -> file.copy(content = file.content.replace(query, replacement)) },
                editorText = current.editorText.replace(query, replacement))
        }
        persist()
    }

    fun gitChanges(): List<GitChange> = _state.value.files.map { GitChange(it.path, "Almacenamiento local · sin Git conectado") }
}
