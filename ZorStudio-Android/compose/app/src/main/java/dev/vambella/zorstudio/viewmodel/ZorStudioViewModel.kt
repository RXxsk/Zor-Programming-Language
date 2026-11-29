package dev.vambella.zorstudio.viewmodel

import android.app.Application
import androidx.lifecycle.AndroidViewModel
import androidx.lifecycle.viewModelScope
import dev.vambella.zorstudio.model.*
import dev.vambella.zorstudio.runtime.ZorPreviewRuntime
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
    private val _state = MutableStateFlow(loadState())
    val state: StateFlow<StudioUiState> = _state.asStateFlow()
    private val undo = ArrayDeque<String>()
    private val redo = ArrayDeque<String>()

    init {
        if (_state.value.files.isEmpty()) seedProject()
        selectFile(_state.value.activePath)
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
        val response = when (trimmed) {
            "zorc --version" -> "zorc no está instalado en esta versión Android."
            "zorc nuevo" -> "Usa Explorador → Nuevo archivo para crear un documento."
            "zorc compilar", "zorc ejecutar" -> "El compilador nativo zorc todavía no está integrado en Android."
            "help", "ayuda" -> "Comandos disponibles: ayuda, clear, zorc --version, zorc nuevo, zorc compilar, zorc ejecutar"
            "clear" -> { _state.update { it.copy(terminal = emptyList()) }; "" }
            else -> "Comando no reconocido. Escribe ayuda."
        }
        if (response.isNotEmpty()) appendTerminal("$ $trimmed\n$response")
    }

    private fun appendTerminal(text: String, error: Boolean = false) =
        _state.update { it.copy(terminal = (it.terminal + TerminalLine(text, error)).takeLast(300)) }

    fun gitChanges(): List<GitChange> = _state.value.files.map { GitChange(it.path, "Almacenamiento local · sin Git conectado") }
}
