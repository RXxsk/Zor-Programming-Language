package dev.vambella.zorstudio

import android.os.Bundle
import android.view.WindowManager
import android.webkit.ConsoleMessage
import android.webkit.WebChromeClient
import android.webkit.WebView
import android.webkit.WebViewClient
import androidx.activity.ComponentActivity
import androidx.activity.compose.BackHandler
import androidx.activity.compose.setContent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.ui.platform.LocalContext
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.foundation.verticalScroll
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.draw.clip
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.viewinterop.AndroidView
import androidx.core.view.WindowCompat
import androidx.core.view.WindowInsetsCompat
import androidx.core.view.WindowInsetsControllerCompat
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.vambella.zorstudio.model.*
import dev.vambella.zorstudio.syntax.ZorSyntaxTransformation
import dev.vambella.zorstudio.ui.theme.ZorTheme
import dev.vambella.zorstudio.viewmodel.ZorStudioViewModel
import org.json.JSONArray
import org.json.JSONObject

private val Black = Color(0xFF000000)
private val Panel = Color(0xFF0B0B0D)
private val Raised = Color(0xFF141417)
private val Line = Color(0xFF222226)
private val Dim = Color(0xFF8A8A93)
private val Foreground = Color(0xFFE4E4E7)
private val White = Color.White
private val Mono = FontFamily.Monospace

private data class LocalCommit(val message: String, val files: List<ZorFileNode>, val date: String)
private data class StudioPalette(
    val name: String, val accent: Color, val keyword: Color, val string: Color, val tag: Color,
    val comment: Color = Color(0xFF6A9955), val number: Color = Color(0xFFB5CEA8)
)

private val palettes = listOf(
    StudioPalette("Zor", Color(0xFF8B8CFF), Color(0xFFFF7AB2), Color(0xFFFFD479), Color(0xFF6EE7F9)),
    StudioPalette("VS Code", Color(0xFF3794FF), Color(0xFFC586C0), Color(0xFFCE9178), Color(0xFF569CD6)),
    StudioPalette("Blanco", White, Color(0xFFC792EA), Color(0xFFA5E075), Color(0xFF6CB6FF)),
    StudioPalette("Drácula", Color(0xFFBD93F9), Color(0xFFFF79C6), Color(0xFFF1FA8C), Color(0xFF8BE9FD)),
    StudioPalette("Matrix", Color(0xFF39FF88), Color(0xFF39FF88), Color(0xFFB6FFCE), Color(0xFF00C896)),
    StudioPalette("Océano", Color(0xFF4FC3F7), Color(0xFF82AAFF), Color(0xFFC3E88D), Color(0xFF89DDFF)),
    StudioPalette("Atardecer", Color(0xFFFF8A65), Color(0xFFFF6E9C), Color(0xFFFFD166), Color(0xFFFFAB91))
)

private val templates = linkedMapOf(
    "principal.zor" to "# Mi primer programa Zor\ndefinir mensaje = \"Hola desde Zor\"\nmostrar mensaje\n",
    "tarea.zor" to "tarea saludar\n    mostrar \"Hola desde una tarea\"\n",
    "concurrencia.zor" to "en paralelo\n    hilo primero\n        mostrar \"Hola desde Zor\"\n",
    "index.html" to "<!DOCTYPE html>\n<html>\n<head>\n  <title>Zor Studio</title>\n</head>\n<body>\n  <h1>Hola desde Zor</h1>\n</body>\n</html>"
)

private val snippets = listOf(
    "Saludo Zor" to "definir mensaje = \"Hola desde Zor\"\nmostrar mensaje",
    "Tarea" to "tarea saludar\n    mostrar \"Hola desde Zor\"",
    "Condición" to "si verdadero\n    mostrar \"Condición válida\"",
    "Concurrencia" to "en paralelo\n    hilo primero\n        mostrar \"Hilo 1\"",
    "HTML base" to "<!DOCTYPE html>\n<html>\n<body>\n  <h1>Hola desde Zor</h1>\n</body>\n</html>"
)

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        WindowCompat.setDecorFitsSystemWindows(window, false)
        window.setSoftInputMode(WindowManager.LayoutParams.SOFT_INPUT_ADJUST_RESIZE)
        hideSystemNavigation()
        setContent { ZorStudioRoot() }
    }

    override fun onWindowFocusChanged(hasFocus: Boolean) {
        super.onWindowFocusChanged(hasFocus)
        if (hasFocus) hideSystemNavigation()
    }

    private fun hideSystemNavigation() {
        WindowInsetsControllerCompat(window, window.decorView).apply {
            systemBarsBehavior = WindowInsetsControllerCompat.BEHAVIOR_SHOW_TRANSIENT_BARS_BY_SWIPE
            isAppearanceLightStatusBars = false
            hide(WindowInsetsCompat.Type.navigationBars())
        }
    }
}

@Composable
private fun ZorStudioRoot() {
    val vm: ZorStudioViewModel = viewModel()
    val state by vm.state.collectAsState()
    val context = LocalContext.current
    val uiPrefs = remember { context.getSharedPreferences("zor_studio_ui_v1", 0) }
    val importLauncher = rememberLauncherForActivityResult(ActivityResultContracts.OpenMultipleDocuments()) { uris ->
        uris.forEach { uri ->
            val text = runCatching { context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() } }.getOrNull().orEmpty()
            val name = uri.lastPathSegment?.substringAfterLast(':')?.substringAfterLast('/')?.takeIf { it.isNotBlank() } ?: "importado.zor"
            vm.createFileWithContent(name, text)
        }
        if (uris.isNotEmpty()) vm.setSection(StudioSection.EXPLORER)
    }
    val exportLauncher = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        if (uri != null) runCatching {
            context.contentResolver.openOutputStream(uri)?.use { it.write(state.editorText.toByteArray(Charsets.UTF_8)) }
        }
    }
    var tabs by remember { mutableStateOf(listOf(state.activePath)) }
    var commitMessage by remember { mutableStateOf("") }
    var commits by remember { mutableStateOf(readLocalCommits(uiPrefs)) }
    var selectedPalette by remember { mutableStateOf(palettes.firstOrNull { it.name == uiPrefs.getString("palette", "Zor") } ?: palettes.first { it.name == "Zor" }) }
    var syntaxEnabled by remember { mutableStateOf(uiPrefs.getBoolean("syntax", true)) }
    var autoCloseEnabled by remember { mutableStateOf(uiPrefs.getBoolean("autoClose", true)) }
    var lineNumbersEnabled by remember { mutableStateOf(uiPrefs.getBoolean("lineNumbers", true)) }
    var wrapEnabled by remember { mutableStateOf(uiPrefs.getBoolean("wrap", false)) }
    var symbolBarEnabled by remember { mutableStateOf(uiPrefs.getBoolean("symbolBar", true)) }
    var tabSize by remember { mutableIntStateOf(uiPrefs.getInt("tabSize", 2)) }
    var commandPalette by remember { mutableStateOf(false) }
    var replaceText by remember { mutableStateOf("") }
    var createName by remember { mutableStateOf("") }

    LaunchedEffect(state.activePath, state.files.map { it.path }) {
        val availablePaths = state.files.map { it.path }.toSet()
        tabs = tabs.filter { it in availablePaths }
        if (state.activePath in availablePaths && state.activePath !in tabs) tabs = tabs + state.activePath
    }
    LaunchedEffect(selectedPalette.name, syntaxEnabled, autoCloseEnabled, lineNumbersEnabled, wrapEnabled, symbolBarEnabled, tabSize) {
        uiPrefs.edit()
            .putString("palette", selectedPalette.name)
            .putBoolean("syntax", syntaxEnabled)
            .putBoolean("autoClose", autoCloseEnabled)
            .putBoolean("lineNumbers", lineNumbersEnabled)
            .putBoolean("wrap", wrapEnabled)
            .putBoolean("symbolBar", symbolBarEnabled)
            .putInt("tabSize", tabSize)
            .apply()
    }
    LaunchedEffect(commits) {
        uiPrefs.edit().putString("commits", writeLocalCommits(commits)).apply()
    }

    val mainSections = listOf(StudioSection.HOME, StudioSection.EXPLORER, StudioSection.CODE, StudioSection.PREVIEW, StudioSection.SETTINGS)
    val isMain = state.activeSection in mainSections
    BackHandler(state.activeSection != StudioSection.HOME) {
        vm.setSection(if (isMain) StudioSection.HOME else StudioSection.SETTINGS)
    }

    ZorTheme(true) {
        Surface(Modifier.fillMaxSize(), color = Black) {
            Column(Modifier.fillMaxSize().background(Black).imePadding()) {
                StudioHeader(
                    state = state,
                    onSearch = { commandPalette = true },
                    onRun = { vm.setSection(StudioSection.PREVIEW) },
                    onBack = { vm.setSection(StudioSection.SETTINGS) },
                    showBack = !isMain
                )
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    when (state.activeSection) {
                        StudioSection.HOME -> HomeScreen(state, vm, selectedPalette, onImport = { importLauncher.launch(arrayOf("*/*")) }, onTemplate = { name ->
                            val code = templates[name] ?: return@HomeScreen
                            val existing = state.files.firstOrNull { it.path.substringAfterLast('/') == name }
                            if (existing != null) {
                                vm.selectFile(existing.path)
                                vm.updateEditor(code)
                            } else {
                                vm.createFileWithContent(name, code)
                            }
                            vm.setSection(StudioSection.CODE)
                        })
                        StudioSection.EXPLORER -> ExplorerScreen(state, vm, createName, { createName = it })
                        StudioSection.CODE -> EditorScreen(
                            state, vm, tabs, { tabs = it }, syntaxEnabled, autoCloseEnabled, lineNumbersEnabled,
                            wrapEnabled, symbolBarEnabled, tabSize, selectedPalette
                        )
                        StudioSection.SEARCH -> SearchScreen(state, vm, replaceText, { replaceText = it })
                        StudioSection.VERSIONS, StudioSection.GIT -> VersionsScreen(
                            state, vm, commitMessage, { commitMessage = it }, commits,
                            { commits = it }
                        )
                        StudioSection.PREVIEW -> PreviewScreen(state, vm)
                        StudioSection.TERMINAL -> TerminalScreen(state, vm)
                        StudioSection.SNIPPETS, StudioSection.AI -> SnippetsScreen(state, vm)
                        StudioSection.EXTENSIONS -> ExtensionsScreen(
                            syntaxEnabled, { syntaxEnabled = it },
                            autoCloseEnabled, { autoCloseEnabled = it },
                            lineNumbersEnabled, { lineNumbersEnabled = it },
                            wrapEnabled, { wrapEnabled = it },
                            symbolBarEnabled, { symbolBarEnabled = it }
                        )
                        StudioSection.THEMES -> ThemesScreen(selectedPalette, { selectedPalette = it })
                        StudioSection.SETTINGS, StudioSection.MORE -> SettingsScreen(
                            state, vm, tabSize, { tabSize = it },
                            onNavigate = vm::setSection,
                            onShowAll = { commandPalette = true },
                            onExport = { exportLauncher.launch(state.activePath.substringAfterLast('/')) },
                            onReset = {
                                uiPrefs.edit().clear().apply()
                                commits = emptyList()
                                selectedPalette = palettes.first { it.name == "Zor" }
                                syntaxEnabled = true
                                autoCloseEnabled = true
                                lineNumbersEnabled = true
                                wrapEnabled = false
                                symbolBarEnabled = true
                                tabSize = 2
                                tabs = listOf("src/principal.zor")
                                commitMessage = ""
                                replaceText = ""
                                createName = ""
                                vm.resetProject()
                            }
                        )
                    }
                }
                StudioNavigation(state.activeSection, vm::setSection)
            }
            if (state.showNewFileDialog) {
                AlertDialog(
                    onDismissRequest = { vm.showCreateDialog(false) },
                    title = { Text("Nuevo archivo", color = White) },
                    text = {
                        OutlinedTextField(
                            value = state.newFileName,
                            onValueChange = vm::setNewFileName,
                            singleLine = true,
                            label = { Text("Nombre del archivo") },
                            placeholder = { Text("principal.zor") }
                        )
                    },
                    confirmButton = {
                        TextButton(onClick = vm::createFile) { Text("Crear", color = White) }
                    },
                    dismissButton = {
                        TextButton(onClick = { vm.showCreateDialog(false) }) { Text("Cancelar", color = Dim) }
                    },
                    containerColor = Panel
                )
            }
            if (commandPalette) {
                CommandPalette(
                    state = state,
                    onClose = { commandPalette = false },
                    onNavigate = { vm.setSection(it); commandPalette = false },
                    onOpen = { vm.selectFile(it); vm.setSection(StudioSection.CODE); commandPalette = false }
                )
            }
        }
    }
}

@Composable
private fun StudioHeader(state: StudioUiState, onSearch: () -> Unit, onRun: () -> Unit, onBack: () -> Unit, showBack: Boolean) {
    val title = when (state.activeSection) {
        StudioSection.HOME -> "Inicio"
        StudioSection.EXPLORER -> "Explorador"
        StudioSection.CODE -> "Editor"
        StudioSection.SEARCH -> "Buscar"
        StudioSection.VERSIONS, StudioSection.GIT -> "Versiones"
        StudioSection.PREVIEW -> "Vista previa"
        StudioSection.TERMINAL -> "Terminal"
        StudioSection.SNIPPETS, StudioSection.AI -> "Snippets"
        StudioSection.EXTENSIONS -> "Extensiones"
        StudioSection.THEMES -> "Temas"
        else -> "Ajustes"
    }
    Row(
        Modifier.fillMaxWidth().height(68.dp).background(Black).padding(start = 18.dp, end = 18.dp, top = WindowInsets.statusBars.asPaddingValues().calculateTopPadding()),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        if (showBack) {
            IconButton(onClick = onBack, modifier = Modifier.size(34.dp)) {
                Icon(Icons.Rounded.ArrowBack, "Volver", tint = White)
            }
        }
        Column(Modifier.weight(1f)) {
            Text(title, color = White, fontSize = 20.sp, fontWeight = FontWeight.Bold)
            Text("mi-proyecto en main", color = Dim, fontSize = 11.sp)
        }
        IconButton(onClick = onSearch, modifier = Modifier.size(42.dp).background(Raised, CircleShape)) {
            Icon(Icons.Rounded.Search, "Paleta de comandos", tint = Foreground)
        }
        IconButton(onClick = onRun, modifier = Modifier.size(42.dp).background(White, CircleShape)) {
            Icon(Icons.Rounded.PlayArrow, "Ejecutar", tint = Black)
        }
    }
}

@Composable
private fun StudioNavigation(active: StudioSection, onSelect: (StudioSection) -> Unit) {
    val entries = listOf(
        Triple(StudioSection.HOME, Icons.Rounded.Home, "Inicio"),
        Triple(StudioSection.EXPLORER, Icons.Rounded.FolderOpen, "Archivos"),
        Triple(StudioSection.CODE, Icons.Rounded.Code, "Editor"),
        Triple(StudioSection.PREVIEW, Icons.Rounded.PlayArrow, "Vista"),
        Triple(StudioSection.SETTINGS, Icons.Rounded.Tune, "Ajustes")
    )
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp)
            .background(Color(0xFF101015), CircleShape)
            .border(1.dp, Color(0xFF26262F), CircleShape)
            .padding(5.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.SpaceEvenly
    ) {
        entries.forEach { (section, icon, label) ->
            val selected = active == section ||
                (active in listOf(StudioSection.SEARCH, StudioSection.VERSIONS, StudioSection.GIT, StudioSection.TERMINAL,
                    StudioSection.SNIPPETS, StudioSection.AI, StudioSection.EXTENSIONS, StudioSection.THEMES, StudioSection.MORE) &&
                    section == StudioSection.SETTINGS)
            Row(
                Modifier.weight(if (selected) 2.5f else 1f).height(46.dp)
                    .background(if (selected) White else Color.Transparent, CircleShape)
                    .clickable { onSelect(section) }.padding(horizontal = 7.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.Center
            ) {
                Icon(icon, null, tint = if (selected) Black else Dim, modifier = Modifier.size(21.dp))
                if (selected) {
                    Spacer(Modifier.width(7.dp))
                    Text(label, color = Black, fontSize = 12.sp, fontWeight = FontWeight.Bold, maxLines = 1)
                }
            }
        }
    }
}

@Composable
private fun PageColumn(content: @Composable ColumnScope.() -> Unit) {
    Column(
        Modifier.fillMaxSize().verticalScroll(rememberScrollState()).padding(start = 18.dp, end = 18.dp, top = 6.dp, bottom = 18.dp),
        verticalArrangement = Arrangement.spacedBy(14.dp),
        content = content
    )
}

@Composable
private fun PageHeading(title: String, subtitle: String = "", eyebrow: String? = null) {
    Column(Modifier.fillMaxWidth().padding(top = 7.dp, bottom = 3.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
        if (eyebrow != null) Text(eyebrow.uppercase(), color = Dim, fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.4.sp)
        Text(title, color = White, fontSize = 24.sp, fontWeight = FontWeight.Bold, letterSpacing = (-.6).sp)
        if (subtitle.isNotEmpty()) Text(subtitle, color = Dim, fontSize = 11.sp)
    }
}

@Composable
private fun SectionLabel(text: String) {
    Text(text, color = White, fontSize = 15.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.padding(top = 5.dp))
}

@Composable
private fun StudioCard(modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxWidth().background(Panel, RoundedCornerShape(20.dp))
            .border(1.dp, Line, RoundedCornerShape(20.dp)).padding(14.dp),
        verticalArrangement = Arrangement.spacedBy(10.dp),
        content = content
    )
}

@Composable
private fun PrimaryButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier, icon: (@Composable () -> Unit)? = null) {
    Button(
        onClick = onClick,
        modifier = modifier.height(44.dp),
        shape = RoundedCornerShape(8.dp),
        colors = ButtonDefaults.buttonColors(containerColor = White, contentColor = Black),
        contentPadding = PaddingValues(horizontal = 13.dp)
    ) {
        if (icon != null) {
            icon()
            Spacer(Modifier.width(7.dp))
        }
        Text(text, fontSize = 12.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun SecondaryButton(text: String, onClick: () -> Unit, modifier: Modifier = Modifier) {
    OutlinedButton(
        onClick = onClick,
        modifier = modifier.height(44.dp),
        shape = RoundedCornerShape(8.dp),
        border = androidx.compose.foundation.BorderStroke(1.dp, Line),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = White)
    ) { Text(text, fontSize = 12.sp, fontWeight = FontWeight.SemiBold) }
}

@Composable
private fun HomeScreen(state: StudioUiState, vm: ZorStudioViewModel, palette: StudioPalette, onImport: () -> Unit, onTemplate: (String) -> Unit) {
    PageColumn {
        Column {
            Text("mi-proyecto", color = White, fontSize = 34.sp, fontFamily = Mono, fontWeight = FontWeight.Bold, letterSpacing = (-2).sp)
            Text("${state.files.size} archivos · ${state.files.sumOf { it.content.length }} caracteres · Zor local", color = Dim, fontSize = 11.sp)
            Row(Modifier.fillMaxWidth().height(6.dp).padding(top = 2.dp), horizontalArrangement = Arrangement.spacedBy(3.dp)) {
                state.files.forEach { file ->
                    Box(Modifier.weight(file.content.length.coerceAtLeast(1).toFloat()).fillMaxHeight().background(fileAccent(file.path), RoundedCornerShape(3.dp)))
                }
            }
        }
        Column(
            Modifier.fillMaxWidth().background(Color(0xFF0C0C11), RoundedCornerShape(26.dp))
                .border(1.dp, Color(0xFF2B2B38), RoundedCornerShape(26.dp))
        ) {
            Box(
                Modifier.fillMaxWidth().height(156.dp).background(Black, RoundedCornerShape(topStart = 25.dp, topEnd = 25.dp))
                    .padding(16.dp)
            ) {
                Text(
                    state.files.firstOrNull { it.path == state.activePath }?.content?.lines()?.take(7)?.joinToString("\n").orEmpty(),
                    color = palette.string, fontFamily = Mono, fontSize = 10.sp, lineHeight = 15.sp
                )
            }
            Row(
                Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 14.dp),
                verticalAlignment = Alignment.CenterVertically,
                horizontalArrangement = Arrangement.spacedBy(8.dp)
            ) {
                Text(state.activePath.substringAfterLast('.').take(4).uppercase(), color = fileAccent(state.activePath),
                    fontFamily = Mono, fontSize = 10.sp, fontWeight = FontWeight.Bold)
                Text(state.activePath.substringAfterLast('/'), color = White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold,
                    modifier = Modifier.weight(1f))
                Box(
                    Modifier.background(White, CircleShape).clickable { vm.setSection(StudioSection.CODE) }
                        .padding(horizontal = 16.dp, vertical = 9.dp)
                ) { Text("Continuar", color = Black, fontSize = 12.sp, fontWeight = FontWeight.Bold) }
            }
        }
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            QuickTile("Nuevo archivo", Icons.Rounded.Add, Modifier.weight(1f), primary = true) { vm.showCreateDialog(true) }
            QuickTile("Abrir del teléfono", Icons.Rounded.FolderOpen, Modifier.weight(1f), onClick = onImport)
        }
        SectionLabel("Plantillas")
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()), horizontalArrangement = Arrangement.spacedBy(10.dp)) {
            templates.forEach { (name, code) ->
                Column(
                    Modifier.width(134.dp).background(Panel, RoundedCornerShape(18.dp))
                        .border(1.dp, Line, RoundedCornerShape(18.dp))
                        .clickable { onTemplate(name) }.padding(9.dp),
                    verticalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    Box(Modifier.fillMaxWidth().height(88.dp).background(Black, RoundedCornerShape(12.dp)).padding(7.dp)) {
                        Text(code.lines().take(5).joinToString("\n"), color = palette.keyword, fontSize = 6.sp, lineHeight = 9.sp, fontFamily = Mono)
                    }
                    Text(name, color = White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
                }
            }
        }
        SectionLabel("Recientes")
        state.files.take(4).forEach { file ->
            FileRow(file, file.path == state.activePath, onClick = { vm.selectFile(file.path); vm.setSection(StudioSection.CODE) })
        }
        Spacer(Modifier.height(8.dp))
    }
}

@Composable
private fun QuickTile(
    label: String, icon: androidx.compose.ui.graphics.vector.ImageVector, modifier: Modifier = Modifier,
    primary: Boolean = false, onClick: () -> Unit
) {
    val fill = if (primary) White else Panel
    val foreground = if (primary) Black else White
    Row(
        modifier.background(fill, RoundedCornerShape(18.dp)).border(1.dp, if (primary) White else Line, RoundedCornerShape(18.dp))
            .clickable(onClick = onClick).padding(horizontal = 14.dp, vertical = 16.dp),
        verticalAlignment = Alignment.CenterVertically,
        horizontalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Icon(icon, null, tint = foreground, modifier = Modifier.size(21.dp))
        Text(label, color = foreground, fontSize = 13.sp, fontWeight = FontWeight.Medium)
    }
}

@Composable
private fun FileRow(file: ZorFileNode, selected: Boolean, onClick: () -> Unit, onDelete: (() -> Unit)? = null) {
    Row(
        Modifier.fillMaxWidth().background(if (selected) Raised else Panel, RoundedCornerShape(11.dp))
            .border(1.dp, if (selected) Color(0xFF45454B) else Line, RoundedCornerShape(11.dp))
            .clickable(onClick = onClick).padding(horizontal = 10.dp, vertical = 9.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Text(file.path.substringAfterLast('.').take(4).uppercase(), color = fileAccent(file.path), fontSize = 10.sp, fontFamily = Mono, fontWeight = FontWeight.Bold,
            modifier = Modifier.width(35.dp))
        Column(Modifier.weight(1f)) {
            Text(file.name, color = White, fontSize = 12.sp, fontFamily = Mono)
            Text(file.path, color = Dim, fontSize = 9.sp)
        }
        if (onDelete != null) {
            IconButton(onClick = onDelete, modifier = Modifier.size(30.dp)) { Icon(Icons.Rounded.Delete, "Borrar", tint = Dim, modifier = Modifier.size(17.dp)) }
        } else {
            Icon(Icons.Rounded.ChevronRight, null, tint = Dim, modifier = Modifier.size(18.dp))
        }
    }
}

@Composable
private fun ExplorerScreen(state: StudioUiState, vm: ZorStudioViewModel, createName: String, onCreateName: (String) -> Unit) {
    Column(Modifier.fillMaxSize().padding(horizontal = 18.dp, vertical = 6.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            OutlinedTextField(
                value = createName, onValueChange = onCreateName, modifier = Modifier.weight(1f),
                placeholder = { Text("Nuevo archivo, ej. principal.zor", fontSize = 11.sp) }, singleLine = true
            )
            PrimaryButton("Crear", {
                vm.setNewFileName(createName)
                vm.showCreateDialog(true)
                onCreateName("")
            })
        }
        SectionLabel("▾ mi-proyecto")
        LazyColumn(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(7.dp), contentPadding = PaddingValues(vertical = 6.dp)) {
            items(state.files, key = { it.path }) { file ->
                FileRow(file, file.path == state.activePath,
                    onClick = { vm.selectFile(file.path); vm.setSection(StudioSection.CODE) },
                    onDelete = { vm.deleteFile(file.path) })
            }
            if (state.files.isEmpty()) item { Text("No hay archivos. Crea uno para comenzar.", color = Dim, fontSize = 12.sp) }
        }
    }
}

@Composable
private fun EditorScreen(
    state: StudioUiState, vm: ZorStudioViewModel, tabs: List<String>, onTabs: (List<String>) -> Unit,
    syntaxEnabled: Boolean, autoCloseEnabled: Boolean, lineNumbersEnabled: Boolean, wrapEnabled: Boolean, symbolBarEnabled: Boolean,
    tabSize: Int, palette: StudioPalette
) {
    var editorValue by remember(state.activePath) { mutableStateOf(TextFieldValue(state.editorText)) }
    LaunchedEffect(state.activePath, state.editorText) {
        if (editorValue.text != state.editorText) {
            editorValue = TextFieldValue(state.editorText, selection = TextRange(state.editorText.length))
        }
    }
    fun insertAtCursor(value: String) {
        val start = editorValue.selection.min
        val end = editorValue.selection.max
        val nextText = editorValue.text.replaceRange(start, end, value)
        val cursor = start + value.length
        editorValue = TextFieldValue(nextText, selection = TextRange(cursor))
        vm.updateEditor(nextText)
    }

    val cursorOffset = editorValue.selection.start.coerceIn(0, editorValue.text.length)
    val cursorPrefix = editorValue.text.substring(0, cursorOffset)
    val cursorLine = cursorPrefix.count { it == '\n' } + 1
    val cursorColumn = cursorPrefix.substringAfterLast('\n').length + 1
    Column(Modifier.fillMaxSize().background(Black)) {
        Row(Modifier.fillMaxWidth().horizontalScroll(rememberScrollState()).background(Black).padding(horizontal = 12.dp, vertical = 4.dp),
            verticalAlignment = Alignment.CenterVertically) {
            tabs.forEach { path ->
                Row(
                    Modifier.padding(end = 6.dp).background(if (path == state.activePath) Raised else Color.Transparent,
                        RoundedCornerShape(30.dp)).border(1.dp, if (path == state.activePath) palette.accent else Line, RoundedCornerShape(30.dp))
                        .clickable { vm.selectFile(path) }.padding(horizontal = 11.dp, vertical = 7.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text(path.substringAfterLast('/'), color = if (path == state.activePath) White else Dim, fontSize = 11.sp)
                    Spacer(Modifier.width(5.dp))
                    Text("×", color = Dim, modifier = Modifier.clickable {
                        val updated = tabs.filterNot { it == path }
                        onTabs(updated)
                        if (path == state.activePath) {
                            updated.lastOrNull()?.let(vm::selectFile) ?: vm.setSection(StudioSection.EXPLORER)
                        }
                    })
                }
            }
        }
        Text("mi-proyecto  ›  ${state.activePath}", color = Dim, fontSize = 11.sp, modifier = Modifier.padding(horizontal = 12.dp, vertical = 7.dp))
        Row(Modifier.weight(1f).fillMaxWidth().padding(bottom = 2.dp)) {
            if (lineNumbersEnabled && !wrapEnabled) {
                Column(Modifier.background(Black).padding(start = 8.dp, end = 9.dp, top = 10.dp), horizontalAlignment = Alignment.End) {
                    repeat((state.editorText.count { it == '\n' } + 1).coerceAtMost(500)) { line ->
                        Text((line + 1).toString(), color = Color(0xFF55555E), fontFamily = Mono, fontSize = state.fontSize.sp, lineHeight = (state.fontSize + 8).sp)
                    }
                }
            }
            BasicTextField(
                value = editorValue,
                onValueChange = { incoming ->
                    var next = incoming
                    if (autoCloseEnabled && incoming.text.length == editorValue.text.length + 1) {
                        val cursor = incoming.selection.start
                        val typed = incoming.text.getOrNull(cursor - 1)
                        val closing = when (typed) {
                            '{' -> "}"; '(' -> ")"; '[' -> "]"; '"' -> "\""; '\'' -> "'"; else -> null
                        }
                        if (closing != null && cursor > 0) {
                            val completed = incoming.text.substring(0, cursor) + closing + incoming.text.substring(cursor)
                            next = incoming.copy(text = completed, selection = TextRange(cursor))
                        }
                    }
                    editorValue = next
                    vm.updateEditor(next.text)
                },
                modifier = Modifier.weight(1f).fillMaxHeight().background(Black)
                    .then(if (wrapEnabled) Modifier else Modifier.horizontalScroll(rememberScrollState()))
                    .padding(10.dp),
                textStyle = TextStyle(color = Foreground, fontFamily = Mono, fontSize = state.fontSize.sp, lineHeight = (state.fontSize + 8).sp),
                visualTransformation = if (syntaxEnabled) ZorSyntaxTransformation(
                    language = state.activePath.substringAfterLast('.', "zor").lowercase(),
                    commentColor = palette.comment, stringColor = palette.string, keywordColor = palette.keyword,
                    commandColor = palette.tag, numberColor = palette.number
                ) else androidx.compose.ui.text.input.VisualTransformation.None,
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, keyboardType = KeyboardType.Ascii),
                decorationBox = { inner ->
                    Box {
                        if (editorValue.text.isEmpty()) Text("# Escribe tu programa Zor…", color = Dim, fontFamily = Mono, fontSize = state.fontSize.sp)
                        inner()
                    }
                }
            )
        }
        if (symbolBarEnabled) {
            Row(Modifier.fillMaxWidth().background(Black).horizontalScroll(rememberScrollState()).padding(7.dp), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                listOf("Tab", "←", "→", "↶", "↷", "{", "}", "(", ")", "[", "]", "<", ">", "/", ";", "=", "\"").forEach { symbol ->
                    Box(
                        Modifier.widthIn(min = 40.dp).height(40.dp).background(Color(0xFF121218), RoundedCornerShape(10.dp))
                            .clickable {
                                when (symbol) {
                                    "↶" -> vm.undo()
                                    "↷" -> vm.redo()
                                    "Tab" -> insertAtCursor(" ".repeat(tabSize))
                                    "←" -> editorValue = editorValue.copy(selection = TextRange((editorValue.selection.start - 1).coerceAtLeast(0)))
                                    "→" -> editorValue = editorValue.copy(selection = TextRange((editorValue.selection.start + 1).coerceAtMost(editorValue.text.length)))
                                    else -> insertAtCursor(symbol)
                                }
                            }.padding(horizontal = 11.dp),
                        contentAlignment = Alignment.Center
                    ) { Text(symbol, color = White, fontFamily = Mono, fontSize = 13.sp) }
                }
            }
        }
        Box(Modifier.fillMaxWidth().height(1.dp).background(Line))
        Row(Modifier.fillMaxWidth().background(Black).padding(horizontal = 12.dp, vertical = 4.dp),
            horizontalArrangement = Arrangement.SpaceBetween) {
            Text("⎇ main", color = palette.accent, fontSize = 11.sp)
            Text("Lín $cursorLine, Col $cursorColumn", color = Dim, fontSize = 11.sp)
            Text("UTF-8", color = Dim, fontSize = 11.sp)
            Text(state.activePath.substringAfterLast('.').uppercase(), color = Dim, fontSize = 11.sp)
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 6.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SecondaryButton("Analizar", vm::analyze, Modifier.weight(1f))
            PrimaryButton("Ejecutar Zor", vm::executePreview, Modifier.weight(1f))
            SecondaryButton("Compilar", { vm.runCommand("zorc compilar") }, Modifier.weight(1f))
        }
    }
}

@Composable
private fun SearchScreen(state: StudioUiState, vm: ZorStudioViewModel, replacement: String, onReplacement: (String) -> Unit) {
    var query by remember { mutableStateOf("") }
    val results = remember(query, state.files) {
        if (query.isBlank()) emptyList() else state.files.flatMap { file ->
            file.content.lines().mapIndexedNotNull { index, line ->
                if (line.contains(query, ignoreCase = true)) Triple(file.path, index + 1, line.trim()) else null
            }
        }
    }
    Column(Modifier.fillMaxSize().padding(horizontal = 18.dp, vertical = 8.dp)) {
        OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth(), placeholder = { Text("Buscar en todos los archivos") }, singleLine = true)
        Row(horizontalArrangement = Arrangement.spacedBy(8.dp), verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(replacement, onReplacement, Modifier.weight(1f), placeholder = { Text("Reemplazar por") }, singleLine = true)
            PrimaryButton("Reemplazar", { vm.replaceInFiles(query, replacement) })
        }
        Text(if (query.isBlank()) "Busca texto en el proyecto" else "${results.size} resultados", color = Dim, fontSize = 11.sp,
            modifier = Modifier.padding(vertical = 8.dp))
        LazyColumn(verticalArrangement = Arrangement.spacedBy(7.dp)) {
            items(results) { (path, line, text) ->
                StudioCard(Modifier.clickable { vm.selectFile(path); vm.setSection(StudioSection.CODE) }) {
                    Text(text, color = White, fontFamily = Mono, fontSize = 11.sp)
                    Text("$path · línea $line", color = Dim, fontSize = 9.sp)
                }
            }
        }
    }
}

@Composable
private fun VersionsScreen(
    state: StudioUiState, vm: ZorStudioViewModel, message: String, onMessage: (String) -> Unit,
    commits: List<LocalCommit>, onCommits: (List<LocalCommit>) -> Unit
) {
    val baseline = commits.firstOrNull()?.files.orEmpty()
    val changed = state.files.filter { file -> baseline.none { it.path == file.path && it.content == file.content } }
    val deleted = baseline.filter { old -> state.files.none { it.path == old.path } }
    PageColumn {
        SectionLabel("Historial local (no es Git real)")
        OutlinedTextField(message, onMessage, Modifier.fillMaxWidth(), placeholder = { Text("Mensaje del commit") }, singleLine = true)
        PrimaryButton("Guardar commit", {
            if (changed.isNotEmpty() || deleted.isNotEmpty()) {
                onCommits(listOf(LocalCommit(message.ifBlank { "Sin mensaje" }, state.files.toList(), java.text.SimpleDateFormat("dd/MM/yyyy HH:mm", java.util.Locale("es")).format(java.util.Date()))).plus(commits).take(20))
                onMessage("")
            }
        }, Modifier.fillMaxWidth())
        SectionLabel("Cambios")
        (changed.map { it.name to "Modificado / nuevo" } + deleted.map { it.name to "Borrado" }).forEach { (name, status) ->
            Row(Modifier.fillMaxWidth().padding(vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
                Text(name, color = White, fontSize = 11.sp, modifier = Modifier.weight(1f))
                Text(status, color = Dim, fontSize = 10.sp)
            }
        }
        if (changed.isEmpty() && deleted.isEmpty()) Text("Sin cambios", color = Dim, fontSize = 11.sp)
        SectionLabel("Commits")
        if (commits.isEmpty()) Text("Aún no hay commits.", color = Dim, fontSize = 11.sp)
        commits.forEachIndexed { index, commit ->
            StudioCard {
                Text(commit.message, color = White, fontWeight = FontWeight.SemiBold, fontSize = 12.sp)
                Text(commit.date, color = Dim, fontSize = 10.sp)
                SecondaryButton("Restaurar", { vm.restoreFiles(commit.files) })
            }
        }
    }
}

@Composable
private fun PreviewScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    var refresh by remember { mutableIntStateOf(0) }
    val html = remember(state.files, state.activePath) {
        buildPreviewDocument(state.files, state.activePath)
    }

    Column(Modifier.fillMaxSize().padding(horizontal = 18.dp, vertical = 8.dp)) {
        PrimaryButton("Actualizar vista", { refresh++ }, Modifier.fillMaxWidth())
        key(refresh) {
            AndroidView(
                factory = { context ->
                    WebView(context).apply {
                        settings.javaScriptEnabled = true
                        settings.domStorageEnabled = true
                        settings.allowFileAccess = false
                        settings.allowContentAccess = false
                        webViewClient = WebViewClient()
                        webChromeClient = object : WebChromeClient() {
                            override fun onConsoleMessage(message: ConsoleMessage): Boolean {
                                val isError = message.messageLevel() == ConsoleMessage.MessageLevel.ERROR
                                vm.addPreviewConsoleMessage(
                                    "[JS ${message.messageLevel().name}] ${message.message()} (${message.sourceId()}:${message.lineNumber()})",
                                    isError
                                )
                                return true
                            }
                        }
                    }
                },
                update = { webView ->
                    if (webView.tag != html) {
                        webView.tag = html
                        webView.loadDataWithBaseURL(null, html, "text/html", "UTF-8", null)
                    }
                },
                modifier = Modifier.weight(1f).fillMaxWidth().background(White, RoundedCornerShape(10.dp))
            )
        }
        Text("Vista local · consola JavaScript conectada a Terminal · actualización $refresh", color = Dim, fontSize = 10.sp)
    }
}

private fun buildPreviewDocument(files: List<ZorFileNode>, activePath: String): String {
    val htmlFile = files.firstOrNull { it.path == activePath && it.path.endsWith(".html", ignoreCase = true) }
        ?: files.firstOrNull { it.path == "index.html" }
        ?: files.firstOrNull { it.path.endsWith(".html", ignoreCase = true) }
        ?: return "<html><body style='font-family:sans-serif;padding:24px'><h2>Vista previa Zor</h2><p>Crea un archivo HTML para mostrar una vista previa.</p></body></html>"

    val projectFiles = files.associateBy { it.path }
    val baseDirectory = htmlFile.path.substringBeforeLast('/', "")
    fun resolveLocalAsset(reference: String): String? {
        val ref = reference.trim().substringBefore('?').substringBefore('#')
        if (ref.isBlank() || ref.startsWith("http://", true) || ref.startsWith("https://", true) ||
            ref.startsWith("//") || ref.startsWith("data:", true) || ref.startsWith("blob:", true) ||
            ref.startsWith("#")) return null

        val parts = ArrayDeque<String>()
        val joined = if (ref.startsWith('/')) ref.removePrefix("/") else listOf(baseDirectory, ref).filter { it.isNotBlank() }.joinToString("/")
        joined.split('/').forEach { part ->
            when (part) {
                "", "." -> Unit
                ".." -> if (parts.isNotEmpty()) parts.removeLast()
                else -> parts.addLast(part)
            }
        }
        val normalized = parts.joinToString("/")
        return projectFiles[normalized]?.content
    }

    val linkPattern = Regex("""<link\b[^>]*href\s*=\s*["']([^"']+)["'][^>]*>""", RegexOption.IGNORE_CASE)
    val scriptPattern = Regex("""<script\b([^>]*?)src\s*=\s*["']([^"']+)["']([^>]*)>\s*</script\s*>""", RegexOption.IGNORE_CASE)
    var document = linkPattern.replace(htmlFile.content) { match ->
        val css = resolveLocalAsset(match.groupValues[1])
        if (css == null) match.value else "<style>\n$css\n</style>"
    }
    document = scriptPattern.replace(document) { match ->
        val script = resolveLocalAsset(match.groupValues[2])
        if (script == null) match.value else "<script${match.groupValues[1]}${match.groupValues[3]}>\n$script\n</script>"
    }
    return document
}

@Composable
private fun TerminalScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    var command by remember { mutableStateOf("") }
    var jsRunner by remember { mutableStateOf<WebView?>(null) }
    DisposableEffect(jsRunner) {
        onDispose {
            jsRunner?.stopLoading()
            jsRunner?.destroy()
        }
    }

    Column(Modifier.fillMaxSize().padding(horizontal = 18.dp, vertical = 8.dp)) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                Text("CONSOLE", color = Dim, fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.4.sp)
                Text("Terminal", color = White, fontSize = 24.sp, fontWeight = FontWeight.Bold)
                Text("Zor y JavaScript · ejecución local", color = Dim, fontSize = 11.sp)
            }
            IconButton(onClick = { vm.runCommand("clear") }) { Icon(Icons.Rounded.DeleteSweep, "Limpiar", tint = White) }
        }
        Column(Modifier.weight(1f).fillMaxWidth().background(Panel, RoundedCornerShape(10.dp)).border(1.dp, Line, RoundedCornerShape(10.dp)).padding(10.dp)) {
            LazyColumn(Modifier.weight(1f)) {
                items(state.terminal) { line ->
                    Text(line.text, color = if (line.error) Color(0xFFFF8585) else Foreground, fontFamily = Mono, fontSize = 11.sp, lineHeight = 17.sp)
                }
                if (state.terminal.isEmpty()) item { Text("Zor terminal. Escribe \"help\".", color = Dim, fontSize = 11.sp) }
            }
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("›", color = White, fontSize = 20.sp)
                BasicTextField(command, { command = it }, Modifier.weight(1f).padding(horizontal = 8.dp, vertical = 12.dp),
                    textStyle = TextStyle(color = White, fontFamily = Mono, fontSize = 12.sp),
                    decorationBox = { inner -> Box { if (command.isEmpty()) Text("run app.js", color = Dim, fontSize = 12.sp); inner() } })
                IconButton(onClick = {
                    val submitted = command.trim()
                    val parts = submitted.split(Regex("\\s+"), limit = 2)
                    val requestedPath = parts.getOrNull(1).orEmpty().trim()
                    val target = if (requestedPath.isBlank()) {
                        state.files.firstOrNull { it.path == state.activePath }
                    } else {
                        state.files.firstOrNull {
                            it.path == requestedPath || it.path.substringAfterLast('/') == requestedPath
                        }
                    }
                    if (parts.firstOrNull() == "run" && target != null) {
                        when {
                            target.path.endsWith(".js", ignoreCase = true) -> {
                                vm.addPreviewConsoleMessage("> run ${target.path}")
                                val runner = jsRunner
                                if (runner == null) {
                                    vm.addPreviewConsoleMessage("El motor JavaScript local todavía no está listo.", true)
                                } else {
                                    runner.tag = target.content
                                    runner.loadDataWithBaseURL(null, "<html><head></head><body></body></html>", "text/html", "UTF-8", null)
                                }
                            }
                            target.path.endsWith(".html", ignoreCase = true) -> {
                                vm.selectFile(target.path)
                                vm.setSection(StudioSection.PREVIEW)
                            }
                            target.path.endsWith(".zor", ignoreCase = true) -> vm.runCommand("run ${target.path}")
                            else -> vm.runCommand(submitted)
                        }
                    } else {
                        vm.runCommand(submitted)
                    }
                    command = ""
                }) { Icon(Icons.Rounded.Send, "Enviar", tint = White) }
            }
        }
        AndroidView(
            factory = { context ->
                WebView(context).apply {
                    alpha = 0f
                    setBackgroundColor(android.graphics.Color.TRANSPARENT)
                    settings.javaScriptEnabled = true
                    settings.domStorageEnabled = true
                    settings.allowFileAccess = false
                    settings.allowContentAccess = false
                    webChromeClient = object : WebChromeClient() {
                        override fun onConsoleMessage(message: ConsoleMessage): Boolean {
                            vm.addPreviewConsoleMessage(
                                "[JS ${message.messageLevel().name}] ${message.message()} (${message.sourceId()}:${message.lineNumber()})",
                                message.messageLevel() == ConsoleMessage.MessageLevel.ERROR
                            )
                            return true
                        }
                    }
                    webViewClient = object : WebViewClient() {
                        override fun onPageFinished(view: WebView, url: String?) {
                            val source = view.tag as? String ?: return
                            view.tag = null
                            view.evaluateJavascript("(0, eval)(${JSONObject.quote(source)})", null)
                        }
                    }
                    jsRunner = this
                }
            },
            modifier = Modifier.size(1.dp)
        )
    }
}

@Composable
private fun SnippetsScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    PageColumn {
        
        snippets.forEach { (title, code) ->
            StudioCard {
                Text(title, color = White, fontWeight = FontWeight.SemiBold, fontSize = 13.sp)
                Text(code, color = Dim, fontFamily = Mono, fontSize = 10.sp, lineHeight = 16.sp)
                TextButton(onClick = {
                    vm.updateEditor(state.editorText + if (state.editorText.isBlank()) code else "\n$code")
                    vm.setSection(StudioSection.CODE)
                }) { Text("Insertar", color = White) }
            }
        }
    }
}

@Composable
private fun ExtensionsScreen(
    syntax: Boolean, onSyntax: (Boolean) -> Unit,
    autoClose: Boolean, onAutoClose: (Boolean) -> Unit,
    numbers: Boolean, onNumbers: (Boolean) -> Unit,
    wrap: Boolean, onWrap: (Boolean) -> Unit,
    symbols: Boolean, onSymbols: (Boolean) -> Unit
) {
    PageColumn {
        
        ExtensionToggle("Colores de sintaxis", "Resalta palabras, textos y etiquetas", syntax, onSyntax)
        ExtensionToggle("Autocierre", "Cierra llaves, paréntesis y comillas", autoClose, onAutoClose)
        ExtensionToggle("Números de línea", "Se ocultan con ajuste de línea", numbers, onNumbers)
        ExtensionToggle("Ajuste de línea", "Evita el desplazamiento lateral", wrap, onWrap)
        ExtensionToggle("Barra de símbolos", "Teclas rápidas sobre el teclado", symbols, onSymbols)
    }
}

@Composable
private fun ExtensionToggle(title: String, description: String, enabled: Boolean, onChange: (Boolean) -> Unit) {
    Row(Modifier.fillMaxWidth().padding(vertical = 12.dp).border(width = 0.dp, color = Color.Transparent),
        verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, color = White, fontSize = 13.sp, fontWeight = FontWeight.Medium)
            Text(description, color = Dim, fontSize = 11.sp)
        }
        Box(
            Modifier.size(44.dp, 24.dp).background(if (enabled) Color(0xFF3794FF) else Color(0xFF333333), CircleShape)
                .clickable { onChange(!enabled) }.padding(3.dp),
            contentAlignment = Alignment.CenterStart
        ) {
            Box(Modifier.offset(x = if (enabled) 20.dp else 0.dp).size(18.dp).background(White, CircleShape))
        }
    }
}

@Composable
private fun ThemesScreen(selected: StudioPalette, onSelect: (StudioPalette) -> Unit) {
    PageColumn {
        SectionLabel("Fondo AMOLED con distintos colores de código")
        palettes.chunked(2).forEach { row ->
            Row(horizontalArrangement = Arrangement.spacedBy(10.dp)) {
                row.forEach { palette ->
                    Column(
                        Modifier.weight(1f).background(Panel, RoundedCornerShape(20.dp))
                            .border(2.dp, if (selected == palette) palette.accent else Line, RoundedCornerShape(20.dp))
                            .clickable { onSelect(palette) }.padding(12.dp),
                        verticalArrangement = Arrangement.spacedBy(10.dp)
                    ) {
                        Text("const app = {\n  nombre: \"Zor\",\n  linea: 128\n};", color = palette.keyword, fontFamily = Mono, fontSize = 10.sp, lineHeight = 16.sp)
                        Text(palette.name, color = White, fontWeight = FontWeight.Bold, fontSize = 12.sp)
                    }
                }
                if (row.size == 1) Spacer(Modifier.weight(1f))
            }
        }
    }
}

@Composable
private fun SettingsScreen(
    state: StudioUiState, vm: ZorStudioViewModel, tabSize: Int, onTabSize: (Int) -> Unit,
    onNavigate: (StudioSection) -> Unit, onShowAll: () -> Unit, onExport: () -> Unit, onReset: () -> Unit
) {
    var confirmReset by remember { mutableStateOf(false) }
    PageColumn {
        
        SectionLabel("Herramientas")
        ToolGrid(
            listOf(
                Triple("Buscar", Icons.Rounded.Search, StudioSection.SEARCH),
                Triple("Terminal", Icons.Rounded.Terminal, StudioSection.TERMINAL),
                Triple("Versiones", Icons.Rounded.AccountTree, StudioSection.VERSIONS),
                Triple("Snippets", Icons.Rounded.AutoAwesome, StudioSection.SNIPPETS)
            ), onNavigate
        )
        SectionLabel("Personalización")
        ToolGrid(
            listOf(
                Triple("Temas", Icons.Rounded.Tune, StudioSection.THEMES),
                Triple("Extensiones", Icons.Rounded.Code, StudioSection.EXTENSIONS)
            ), onNavigate
        )
        SectionLabel("Editor")
        StudioCard {
            Text("Tamaño de letra: ${state.fontSize} px", color = White, fontSize = 12.sp)
            Slider(state.fontSize.toFloat(), { vm.setFontSize(it.toInt()) }, valueRange = 10f..22f,
                colors = SliderDefaults.colors(thumbColor = White, activeTrackColor = White, inactiveTrackColor = Line))
            Row(verticalAlignment = Alignment.CenterVertically) {
                Text("Tamaño del tabulador", color = White, fontSize = 12.sp, modifier = Modifier.weight(1f))
                listOf(2, 4, 8).forEach { size ->
                    TextButton(onClick = { onTabSize(size) }) {
                        Text(if (tabSize == size) "● $size" else "$size", color = if (tabSize == size) White else Dim)
                    }
                }
            }
        }
        SectionLabel("Datos")
        StudioCard {
            SecondaryButton("Ver todas las pantallas", onShowAll, Modifier.fillMaxWidth())
            SecondaryButton("Descargar archivo actual", onExport, Modifier.fillMaxWidth())
            Button(
                onClick = { confirmReset = true },
                modifier = Modifier.fillMaxWidth().height(44.dp),
                shape = RoundedCornerShape(8.dp),
                colors = ButtonDefaults.buttonColors(containerColor = Color(0xFFFF5D5D), contentColor = White)
            ) { Text("Borrar todo", fontSize = 12.sp, fontWeight = FontWeight.Bold) }
        }
        SectionLabel("Zor 1.1")
        Text("Zor Studio · Android · Motor local", color = Dim, fontSize = 10.sp)
    }
    if (confirmReset) {
        AlertDialog(
            onDismissRequest = { confirmReset = false },
            title = { Text("¿Borrar todos los datos?", color = White) },
            text = { Text("Se eliminarán los archivos, el historial local y los ajustes de Zor Studio. Se restaurará el proyecto inicial.", color = Dim) },
            confirmButton = {
                TextButton(onClick = { confirmReset = false; onReset() }) {
                    Text("Borrar todo", color = Color(0xFFFF5D5D))
                }
            },
            dismissButton = {
                TextButton(onClick = { confirmReset = false }) { Text("Cancelar", color = White) }
            },
            containerColor = Panel
        )
    }
}

@Composable
private fun ToolGrid(items: List<Triple<String, androidx.compose.ui.graphics.vector.ImageVector, StudioSection>>, onNavigate: (StudioSection) -> Unit) {
    items.chunked(2).forEach { row ->
        Row(horizontalArrangement = Arrangement.spacedBy(9.dp)) {
            row.forEach { (label, icon, section) ->
                Column(
                    Modifier.weight(1f).background(Panel, RoundedCornerShape(22.dp))
                        .border(1.dp, Line, RoundedCornerShape(22.dp))
                        .clickable { onNavigate(section) }.padding(16.dp),
                    verticalArrangement = Arrangement.spacedBy(7.dp)
                ) {
                    Box(Modifier.size(42.dp).background(Raised, RoundedCornerShape(14.dp)), contentAlignment = Alignment.Center) {
                        Icon(icon, null, tint = White)
                    }
                    Text(label, color = White, fontWeight = FontWeight.Medium, fontSize = 14.sp)
                    Text("Abrir herramienta", color = Dim, fontSize = 12.sp)
                }
            }
            if (row.size == 1) Spacer(Modifier.weight(1f))
        }
    }
}

@Composable
private fun CommandPalette(
    state: StudioUiState, onClose: () -> Unit, onNavigate: (StudioSection) -> Unit, onOpen: (String) -> Unit
) {
    var query by remember { mutableStateOf("") }
    val sections = listOf(
        "Inicio" to StudioSection.HOME, "Archivos" to StudioSection.EXPLORER,
        "Editor" to StudioSection.CODE, "Buscar" to StudioSection.SEARCH,
        "Versiones" to StudioSection.VERSIONS, "Vista previa" to StudioSection.PREVIEW,
        "Terminal" to StudioSection.TERMINAL, "Snippets" to StudioSection.SNIPPETS,
        "Extensiones" to StudioSection.EXTENSIONS, "Temas" to StudioSection.THEMES,
        "Ajustes" to StudioSection.SETTINGS
    )
    AlertDialog(
        onDismissRequest = onClose,
        title = { Text("Paleta de comandos", color = White) },
        text = {
            Column(Modifier.heightIn(max = 420.dp).verticalScroll(rememberScrollState())) {
                OutlinedTextField(query, { query = it }, Modifier.fillMaxWidth(), placeholder = { Text("Escribe un comando o archivo") }, singleLine = true)
                sections.filter { it.first.contains(query, true) }.forEach { (label, section) ->
                    TextButton(onClick = { onNavigate(section) }, modifier = Modifier.fillMaxWidth()) {
                        Text(label, color = White, modifier = Modifier.fillMaxWidth())
                    }
                }
                state.files.filter { it.path.contains(query, true) }.forEach { file ->
                    TextButton(onClick = { onOpen(file.path) }, modifier = Modifier.fillMaxWidth()) {
                        Text(file.path, color = White, modifier = Modifier.fillMaxWidth())
                    }
                }
            }
        },
        confirmButton = { TextButton(onClick = onClose) { Text("Cerrar", color = White) } },
        containerColor = Panel
    )
}

private fun fileAccent(path: String): Color = when (path.substringAfterLast('.', "")) {
    "zor" -> Color(0xFF8B8CFF)
    "html" -> Color(0xFFFF8A65)
    "css" -> Color(0xFF6CB6FF)
    "js" -> Color(0xFFFFD166)
    "py" -> Color(0xFFA5E075)
    else -> White
}

private fun readLocalCommits(prefs: android.content.SharedPreferences): List<LocalCommit> = runCatching {
    val array = JSONArray(prefs.getString("commits", "[]") ?: "[]")
    (0 until array.length()).map { index ->
        val item = array.getJSONObject(index)
        val storedFiles = item.getJSONObject("files")
        val files = storedFiles.keys().asSequence().map { path ->
            ZorFileNode(path, storedFiles.getString(path))
        }.toList()
        LocalCommit(item.optString("message", "Sin mensaje"), files, item.optString("date", ""))
    }
}.getOrDefault(emptyList())

private fun writeLocalCommits(commits: List<LocalCommit>): String {
    val array = JSONArray()
    commits.forEach { commit ->
        val files = JSONObject()
        commit.files.forEach { file -> files.put(file.path, file.content) }
        array.put(JSONObject().put("message", commit.message).put("date", commit.date).put("files", files))
    }
    return array.toString()
}
