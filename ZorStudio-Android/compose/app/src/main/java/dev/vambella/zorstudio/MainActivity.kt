package dev.vambella.zorstudio

import android.os.Bundle
import android.content.Context
import android.net.Uri
import android.provider.OpenableColumns
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
import androidx.compose.foundation.lazy.rememberLazyListState
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.*
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardType
import androidx.compose.ui.text.input.PasswordVisualTransformation
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.lifecycle.viewmodel.compose.viewModel
import dev.vambella.zorstudio.model.*
import dev.vambella.zorstudio.syntax.ZorSyntaxTransformation
import dev.vambella.zorstudio.ui.theme.ZorTheme
import dev.vambella.zorstudio.ui.theme.ZorPalette
import dev.vambella.zorstudio.ui.theme.glassSurface
import dev.vambella.zorstudio.viewmodel.ZorStudioViewModel

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { ZorStudioRoot() }
    }
}

@Composable
private fun ZorStudioRoot() {
    val vm: ZorStudioViewModel = viewModel()
    val state by vm.state.collectAsState()
    ZorTheme(state.darkTheme) {
        Surface(Modifier.fillMaxSize(), color = MaterialTheme.colorScheme.background) {
            Column(Modifier.fillMaxSize().statusBarsPadding().navigationBarsPadding()) {
                StudioHeader(state)
                Box(Modifier.weight(1f).fillMaxWidth()) {
                    when (state.activeSection) {
                        StudioSection.EXPLORER -> ExplorerScreen(state, vm)
                        StudioSection.CODE -> EditorScreen(state, vm)
                        StudioSection.TERMINAL -> TerminalScreen(state, vm)
                        StudioSection.GIT -> GitScreen(state, vm)
                        StudioSection.MORE -> MoreScreen(state, vm)
                    }
                }
                FloatingNavigation(state.activeSection, vm::setSection, state.darkTheme)
            }
            if (state.showNewFileDialog) {
                AlertDialog(
                    onDismissRequest = { vm.showCreateDialog(false) },
                    title = { Text("Nuevo archivo") },
                    text = {
                        OutlinedTextField(
                            value = state.newFileName,
                            onValueChange = vm::setNewFileName,
                            singleLine = true,
                            label = { Text("Nombre del archivo") },
                            placeholder = { Text("principal.zor") }
                        )
                    },
                    confirmButton = { TextButton(onClick = vm::createFile) { Text("Crear") } },
                    dismissButton = { TextButton(onClick = { vm.showCreateDialog(false) }) { Text("Cancelar") } },
                    containerColor = MaterialTheme.colorScheme.surface
                )
            }
        }
    }
}

@Composable
private fun StudioHeader(state: StudioUiState) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(Modifier.size(42.dp).glassSurface(state.darkTheme, 14), contentAlignment = Alignment.Center) {
            Icon(Icons.Rounded.Code, null, tint = MaterialTheme.colorScheme.onBackground, modifier = Modifier.size(24.dp))
        }
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Text("Zor Studio", fontSize = 20.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.5).sp)
            Text("3.0  ·  A. Vambella Dev", fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, letterSpacing = 1.sp)
        }
        Surface(shape = CircleShape, color = MaterialTheme.colorScheme.surfaceVariant) {
            Text("ANDROID", Modifier.padding(horizontal = 10.dp, vertical = 6.dp), fontSize = 9.sp, fontWeight = FontWeight.Bold)
        }
    }
}

@Composable
private fun FloatingNavigation(active: StudioSection, onSelect: (StudioSection) -> Unit, dark: Boolean) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 10.dp, vertical = 8.dp)
            .glassSurface(dark, 22).padding(horizontal = 3.dp, vertical = 6.dp),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically
    ) {
        val icons = listOf(Icons.Rounded.FolderOpen, Icons.Rounded.Code, Icons.Rounded.Terminal, Icons.Rounded.AccountTree, Icons.Rounded.MoreHoriz)
        StudioSection.entries.forEachIndexed { index, section ->
            val selected = active == section
            Column(
                Modifier.weight(1f).clickable { onSelect(section) }.padding(vertical = 4.dp),
                horizontalAlignment = Alignment.CenterHorizontally
            ) {
                Icon(icons[index], section.label, tint = if (selected) MaterialTheme.colorScheme.onBackground else MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(19.dp))
                Text(section.label, fontSize = 9.sp, fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                    color = if (selected) MaterialTheme.colorScheme.onBackground else MaterialTheme.colorScheme.onSurfaceVariant)
                if (selected) Box(Modifier.padding(top = 3.dp).size(14.dp, 2.dp).background(MaterialTheme.colorScheme.onBackground, CircleShape))
            }
        }
    }
}

@Composable
private fun ScreenTitle(title: String, subtitle: String, trailing: @Composable RowScope.() -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 10.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f)) {
            Text(title, fontSize = 23.sp, fontWeight = FontWeight.SemiBold)
            Text(subtitle, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        trailing()
    }
}

@Composable
private fun GlassCard(dark: Boolean, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 5.dp)
        .glassSurface(dark, 16).padding(14.dp), content = content)
}

@Composable
private fun ExplorerScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    val context = androidx.compose.ui.platform.LocalContext.current
    var pendingDelete by remember { mutableStateOf<String?>(null) }
    val openDocument = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.OpenDocument()
    ) { uri: Uri? ->
        if (uri != null) {
            runCatching {
                val name = queryDisplayName(context, uri) ?: "importado.zor"
                val content = context.contentResolver.openInputStream(uri)?.use { input ->
                    input.readBytes().toString(Charsets.UTF_8)
                } ?: error("No se pudo leer el archivo.")
                vm.importFile(name, content)
            }.onFailure {
                vm.reportExplorerError("No se pudo abrir el archivo: ${it.message ?: "error de lectura"}")
            }
        }
    }
    val exportDocument = rememberLauncherForActivityResult(
        contract = ActivityResultContracts.CreateDocument("text/plain")
    ) { uri: Uri? ->
        if (uri != null) {
            val file = state.files.firstOrNull { it.path == state.activePath && !it.isDirectory }
            if (file != null) {
                runCatching {
                    context.contentResolver.openOutputStream(uri)?.use { output ->
                        output.write(file.content.toByteArray(Charsets.UTF_8))
                    } ?: error("No se pudo escribir el archivo.")
                }.onFailure {
                    vm.reportExplorerError("No se pudo exportar el archivo: ${it.message ?: "error de escritura"}")
                }
            }
        }
    }

    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Explorador", "Proyecto local · almacenamiento privado") {
            IconButton(onClick = { openDocument.launch(arrayOf("*/*")) }) {
                Icon(Icons.Rounded.FileOpen, "Abrir archivo")
            }
            IconButton(
                onClick = {
                    val fileName = state.files.firstOrNull { it.path == state.activePath }?.name
                    if (fileName != null) exportDocument.launch(fileName)
                },
                enabled = state.files.any { it.path == state.activePath && !it.isDirectory }
            ) {
                Icon(Icons.Rounded.FileDownload, "Exportar archivo")
            }
            IconButton(onClick = { vm.showCreateDialog(true) }) {
                Icon(Icons.Rounded.Add, "Nuevo archivo")
            }
        }
        OutlinedTextField(
            state.search, vm::setSearch, Modifier.fillMaxWidth().padding(horizontal = 14.dp),
            placeholder = { Text("Buscar archivos") },
            leadingIcon = { Icon(Icons.Rounded.Search, null) },
            singleLine = true
        )
        LazyColumn(Modifier.weight(1f).fillMaxWidth().padding(top = 8.dp)) {
            val filtered = state.files.filter { it.path.contains(state.search, true) }
            items(filtered, key = { it.path }) { file ->
                Row(
                    Modifier.fillMaxWidth().clickable {
                        vm.selectFile(file.path)
                        vm.setSection(StudioSection.CODE)
                    }.padding(start = 20.dp, end = 10.dp, top = 8.dp, bottom = 8.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Icon(
                        if (file.path.endsWith(".zor")) Icons.Rounded.Code else Icons.Rounded.InsertDriveFile,
                        null,
                        tint = MaterialTheme.colorScheme.onSurfaceVariant,
                        modifier = Modifier.size(20.dp)
                    )
                    Column(Modifier.weight(1f).padding(start = 12.dp)) {
                        Text(file.name, fontSize = 13.sp, fontWeight = if (file.path == state.activePath) FontWeight.Bold else FontWeight.Normal)
                        Text(file.path, fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    if (file.path == state.activePath) {
                        Icon(Icons.Rounded.Check, null, modifier = Modifier.size(17.dp))
                    }
                    IconButton(onClick = { pendingDelete = file.path }) {
                        Icon(
                            Icons.Rounded.DeleteOutline,
                            "Eliminar ${file.name}",
                            tint = MaterialTheme.colorScheme.error
                        )
                    }
                }
                HorizontalDivider(color = MaterialTheme.colorScheme.outline.copy(alpha = .16f))
            }
        }
    }

    if (pendingDelete != null) {
        val target = pendingDelete!!
        AlertDialog(
            onDismissRequest = { pendingDelete = null },
            title = { Text("Eliminar archivo") },
            text = { Text("¿Quieres eliminar ${target.substringAfterLast('/')} del proyecto? Esta acción no se puede deshacer.") },
            confirmButton = {
                TextButton(onClick = {
                    vm.deleteFile(target)
                    pendingDelete = null
                }) { Text("Eliminar", color = MaterialTheme.colorScheme.error) }
            },
            dismissButton = {
                TextButton(onClick = { pendingDelete = null }) { Text("Cancelar") }
            },
            containerColor = MaterialTheme.colorScheme.surface
        )
    }
}

private fun queryDisplayName(context: Context, uri: Uri): String? {
    return context.contentResolver.query(uri, arrayOf(OpenableColumns.DISPLAY_NAME), null, null, null)
        ?.use { cursor ->
            if (cursor.moveToFirst()) {
                val index = cursor.getColumnIndex(OpenableColumns.DISPLAY_NAME)
                if (index >= 0) cursor.getString(index) else null
            } else null
        }
}
@Composable
private fun EditorScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize()) {
    ScreenTitle(state.activePath.substringAfterLast('/'), "EDITOR ZOR  ·  UTF-8") {
        IconButton(onClick = vm::undo) { Icon(Icons.Rounded.Undo, "Deshacer") }
        IconButton(onClick = vm::redo) { Icon(Icons.Rounded.Redo, "Rehacer") }
    }
    Row(Modifier.fillMaxWidth().padding(horizontal = 12.dp), horizontalArrangement = Arrangement.spacedBy(7.dp)) {
        OutlinedButton(onClick = vm::analyze, modifier = Modifier.weight(1f)) { Icon(Icons.Rounded.BugReport, null); Text("Analizar") }
        Button(onClick = vm::executePreview, modifier = Modifier.weight(1.2f)) { Icon(Icons.Rounded.PlayArrow, null); Text("Ejecutar · Preview") }
    }
    Row(Modifier.weight(1f).fillMaxWidth().padding(12.dp).glassSurface(state.darkTheme, 16).padding(10.dp)) {
        val lineCount = state.editorText.count { it == '\n' } + 1
        Column(Modifier.padding(end = 10.dp), horizontalAlignment = Alignment.End) {
            repeat(lineCount.coerceAtMost(200)) { Text((it + 1).toString(), color = MaterialTheme.colorScheme.onSurfaceVariant.copy(alpha = .55f), fontSize = state.fontSize.sp, lineHeight = (state.fontSize + 8).sp, fontFamily = FontFamily.Monospace) }
        }
        var previous by remember(state.activePath) { mutableStateOf(state.editorText) }
        BasicTextField(
            value = state.editorText,
            onValueChange = { incoming ->
                val old = previous
                val newlineAdded = incoming.length == old.length + 1 && incoming.count { it == '\n' } == old.count { it == '\n' } + 1
                val cursor = incoming.lastIndexOf('\n')
                val priorLine = if (cursor > 0) incoming.substring(0, cursor).substringAfterLast('\n') else ""
                val next = if (newlineAdded && priorLine.trimEnd().endsWith(":")) incoming.substring(0, cursor + 1) + "    " + incoming.substring(cursor + 1) else incoming
                previous = next
                vm.updateEditor(next)
            },
            modifier = Modifier.fillMaxSize(),
            textStyle = TextStyle(color = MaterialTheme.colorScheme.onBackground, fontFamily = FontFamily.Monospace, fontSize = state.fontSize.sp, lineHeight = (state.fontSize + 8).sp),
            visualTransformation = ZorSyntaxTransformation(),
            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, keyboardType = KeyboardType.Ascii),
            decorationBox = { inner -> Box { if (state.editorText.isEmpty()) Text("# Escribe tu programa Zor…", color = MaterialTheme.colorScheme.onSurfaceVariant); inner() } }
        )
    }
    if (state.diagnostics.isNotEmpty()) {
        Column(
            Modifier.fillMaxWidth().heightIn(max = 140.dp)
                .padding(horizontal = 14.dp, vertical = 4.dp)
                .verticalScroll(rememberScrollState())
                .glassSurface(state.darkTheme, 12)
                .padding(10.dp)
        ) {
            Text("Análisis · Zor v0.1", fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            state.diagnostics.forEach { diagnostic ->
                Text(
                    diagnostic,
                    modifier = Modifier.padding(top = 5.dp),
                    fontSize = 10.sp,
                    color = if (diagnostic.startsWith("OK:")) MaterialTheme.colorScheme.primary else MaterialTheme.colorScheme.error,
                    fontFamily = FontFamily.Monospace
                )
            }
        }
    }
    }
}

@Composable
private fun TerminalScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    val listState = rememberLazyListState()
    LaunchedEffect(state.terminal.size) {
        if (state.terminal.isNotEmpty()) listState.animateScrollToItem(state.terminal.lastIndex)
    }
    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Terminal", "Consola de proyecto · comandos Zor y Git")
        Column(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 14.dp).glassSurface(state.darkTheme, 16).padding(12.dp)) {
            LazyColumn(Modifier.weight(1f), state = listState) {
                items(state.terminal) { line ->
                    Text(
                        line.text,
                        color = if (line.error) Color(0xFFE28C8C) else MaterialTheme.colorScheme.onBackground,
                        fontFamily = FontFamily.Monospace,
                        fontSize = 11.sp,
                        modifier = Modifier.padding(vertical = 3.dp)
                    )
                }
                if (state.terminal.isEmpty()) item {
                    Text("Escribe ayuda para ver los comandos disponibles.", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 12.sp)
                }
            }
            var command by remember { mutableStateOf("") }
            Row(verticalAlignment = Alignment.CenterVertically) {
                OutlinedTextField(
                    command,
                    { command = it },
                    Modifier.weight(1f),
                    singleLine = true,
                    placeholder = { Text("Comando…") },
                    keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, keyboardType = KeyboardType.Ascii)
                )
                IconButton(onClick = { vm.runCommand(command); command = "" }, enabled = command.isNotBlank()) {
                    Icon(Icons.Rounded.Send, "Enviar comando")
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(4.dp)) {
                TextButton(onClick = { vm.runCommand("ayuda") }) { Text("Ayuda", fontSize = 10.sp) }
                TextButton(onClick = { vm.runCommand("zorc analizar") }) { Text("Analizar", fontSize = 10.sp) }
                TextButton(onClick = { vm.runCommand("git status") }) { Text("Git status", fontSize = 10.sp) }
                Spacer(Modifier.weight(1f))
                TextButton(onClick = { vm.runCommand("clear") }) { Text("Limpiar", fontSize = 10.sp) }
            }
        }
    }
}

@Composable
private fun GitScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    var branchPendingDelete by remember { mutableStateOf<String?>(null) }
    var confirmClone by remember { mutableStateOf(false) }
    LaunchedEffect(state.activeSection) {
        if (state.activeSection == StudioSection.GIT) vm.refreshGit()
    }
    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Control de versiones", if (state.gitInitialized) "Repositorio · ${state.gitBranch}" else "Git local · HTTPS") {
            IconButton(onClick = vm::refreshGit, enabled = !state.gitBusy) {
                Icon(Icons.Rounded.Refresh, "Actualizar estado")
            }
        }
        Column(Modifier.fillMaxWidth().heightIn(max = 430.dp).padding(horizontal = 14.dp).glassSurface(state.darkTheme, 16).padding(12.dp).verticalScroll(rememberScrollState())) {
            if (!state.gitInitialized) {
                Text("Conectar un repositorio", fontWeight = FontWeight.SemiBold)
                Text("Inicializa Git en el proyecto actual o clona un repositorio por HTTPS.", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                OutlinedTextField(
                    value = state.gitUsername,
                    onValueChange = vm::setGitUsername,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("Usuario Git (si requiere autenticación)") }
                )
                OutlinedTextField(
                    value = state.gitToken,
                    onValueChange = vm::setGitToken,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    label = { Text("Token personal (PAT)") }
                )
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(if (state.gitCredentialsSaved) "Credenciales protegidas" else "Token opcional", Modifier.weight(1f), fontSize = 9.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    TextButton(onClick = vm::saveGitCredentials, enabled = !state.gitBusy && state.gitUsername.isNotBlank() && state.gitToken.isNotBlank()) { Text("Guardar seguro", fontSize = 10.sp) }
                    TextButton(onClick = vm::clearGitCredentials) { Text("Borrar", fontSize = 10.sp) }
                }
                OutlinedTextField(
                    value = state.gitRemoteUrl,
                    onValueChange = vm::setGitRemoteUrl,
                    modifier = Modifier.fillMaxWidth().padding(top = 8.dp),
                    singleLine = true,
                    label = { Text("URL HTTPS del repositorio") },
                    placeholder = { Text("https://github.com/usuario/proyecto.git") }
                )
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                    OutlinedButton(onClick = vm::initializeGit, enabled = !state.gitBusy, modifier = Modifier.weight(1f)) {
                        Icon(Icons.Rounded.FolderOpen, null); Text("Inicializar")
                    }
                    Button(onClick = { confirmClone = true }, enabled = !state.gitBusy && state.gitRemoteUrl.startsWith("https://"), modifier = Modifier.weight(1f)) {
                        Icon(Icons.Rounded.Download, null); Text("Clonar")
                    }
                }
            } else {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Icon(Icons.Rounded.AccountTree, null, tint = MaterialTheme.colorScheme.primary)
                    Text("  ${state.gitBranch}", fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    Text("${state.gitChanges.size} cambios", fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(6.dp)) {
                    OutlinedButton(onClick = vm::fetchGit, enabled = !state.gitBusy, modifier = Modifier.weight(1f)) {
                        Icon(Icons.Rounded.CloudDownload, null); Text("Fetch")
                    }
                    OutlinedButton(onClick = vm::pullGitAndRefreshProject, enabled = !state.gitBusy, modifier = Modifier.weight(1f)) {
                        Icon(Icons.Rounded.South, null); Text("Pull")
                    }
                    Button(onClick = vm::pushGit, enabled = !state.gitBusy, modifier = Modifier.weight(1f)) {
                        Icon(Icons.Rounded.CloudUpload, null); Text("Push")
                    }
                }
                Button(onClick = vm::stageAllGit, enabled = !state.gitBusy && state.gitChanges.isNotEmpty(), modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.Rounded.PlaylistAddCheck, null); Text("Preparar todos los cambios")
                }
                OutlinedTextField(
                    value = state.gitRemoteUrl,
                    onValueChange = vm::setGitRemoteUrl,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("Remoto origin · HTTPS") },
                    placeholder = { Text("https://github.com/usuario/proyecto.git") }
                )
                OutlinedButton(onClick = vm::configureGitRemote, enabled = !state.gitBusy && state.gitRemoteUrl.startsWith("https://"), modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.Rounded.Link, null); Text("Configurar remoto origin")
                }
                Text("Token personal de GitHub · Contents: Read and write", fontSize = 10.sp, fontWeight = FontWeight.SemiBold, color = MaterialTheme.colorScheme.onSurfaceVariant)
                Text("El token se cifra con Android Keystore y no se guarda en la URL ni en Git config.", fontSize = 9.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                OutlinedTextField(
                    value = state.gitUsername,
                    onValueChange = vm::setGitUsername,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    label = { Text("Usuario Git") }
                )
                OutlinedTextField(
                    value = state.gitToken,
                    onValueChange = vm::setGitToken,
                    modifier = Modifier.fillMaxWidth(),
                    singleLine = true,
                    visualTransformation = PasswordVisualTransformation(),
                    label = { Text("Token personal (PAT)") }
                )
                Row(Modifier.fillMaxWidth(), verticalAlignment = Alignment.CenterVertically) {
                    Text(if (state.gitCredentialsSaved) "Credenciales protegidas en el dispositivo" else "No guardadas", Modifier.weight(1f), fontSize = 9.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    TextButton(onClick = vm::saveGitCredentials, enabled = !state.gitBusy && state.gitUsername.isNotBlank() && state.gitToken.isNotBlank()) { Text("Guardar seguro", fontSize = 10.sp) }
                    TextButton(onClick = vm::clearGitCredentials) { Text("Borrar", fontSize = 10.sp) }
                }
                OutlinedTextField(
                    value = state.gitCommitMessage,
                    onValueChange = vm::setGitCommitMessage,
                    modifier = Modifier.fillMaxWidth(),
                    label = { Text("Mensaje del commit") },
                    placeholder = { Text("Describe los cambios") },
                    minLines = 1,
                    maxLines = 3
                )
                Button(onClick = vm::commitGit, enabled = !state.gitBusy && state.gitCommitMessage.isNotBlank(), modifier = Modifier.fillMaxWidth()) {
                    Icon(Icons.Rounded.Check, null); Text("Crear commit")
                }
            }
            if (state.gitBusy) {
                LinearProgressIndicator(Modifier.fillMaxWidth().padding(top = 8.dp))
            }
        }
        if (state.gitInitialized) {
            LazyColumn(Modifier.weight(1f).fillMaxWidth().padding(top = 6.dp)) {
                item {
                    Text("CAMBIOS", Modifier.padding(start = 18.dp, top = 10.dp, bottom = 5.dp), fontSize = 10.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    if (state.gitChanges.any { it.status.contains("Conflicto", true) }) {
                        Text(
                            "Hay conflictos. Abre cada archivo, resuelve los marcadores de conflicto y pulsa Preparar para marcarlo como resuelto.",
                            Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp).glassSurface(state.darkTheme, 10).padding(10.dp),
                            fontSize = 10.sp,
                            color = MaterialTheme.colorScheme.error
                        )
                    }
                }
                if (state.gitChanges.isEmpty()) {
                    item { Text("El árbol de trabajo está limpio.", Modifier.padding(horizontal = 20.dp, vertical = 10.dp), fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant) }
                } else {
                    items(state.gitChanges, key = { it.path + it.status }) { change ->
                        Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 5.dp), verticalAlignment = Alignment.CenterVertically) {
                            Icon(Icons.Rounded.InsertDriveFile, null, modifier = Modifier.size(17.dp), tint = MaterialTheme.colorScheme.onSurfaceVariant)
                            Column(Modifier.weight(1f).padding(start = 9.dp)) {
                                Text(change.path, fontSize = 11.sp, fontWeight = FontWeight.Medium)
                                Text(change.status, fontSize = 9.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                            }
                            TextButton(onClick = {
                                if (change.status.contains("preparado", true)) vm.unstageGitFile(change.path)
                                else vm.stageGitFile(change.path)
                            }, enabled = !state.gitBusy) {
                                Text(if (change.status.contains("preparado", true)) "Quitar" else "Preparar", fontSize = 10.sp)
                            }
                        }
                        HorizontalDivider(color = MaterialTheme.colorScheme.outline.copy(alpha = .14f))
                    }
                }
                item {
                    Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("RAMAS LOCALES", Modifier.weight(1f), fontSize = 10.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Column(Modifier.fillMaxWidth().padding(horizontal = 14.dp)) {
                        state.gitBranches.forEach { branch ->
                            Row(verticalAlignment = Alignment.CenterVertically) {
                                FilterChip(
                                    selected = branch == state.gitBranch,
                                    onClick = { if (branch != state.gitBranch) vm.checkoutGitBranch(branch) },
                                    label = { Text(branch, fontSize = 10.sp) },
                                    enabled = !state.gitBusy
                                )
                                if (branch != state.gitBranch) {
                                    IconButton(onClick = { branchPendingDelete = branch }, enabled = !state.gitBusy) {
                                        Icon(Icons.Rounded.DeleteOutline, "Eliminar rama $branch", tint = MaterialTheme.colorScheme.error)
                                    }
                                }
                            }
                        }
                    }
                    OutlinedTextField(
                        value = state.gitNewBranchName,
                        onValueChange = vm::setGitNewBranchName,
                        modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp),
                        singleLine = true,
                        label = { Text("Nueva rama") },
                        placeholder = { Text("feature/nueva-funcion") }
                    )
                    OutlinedButton(onClick = vm::createGitBranch, enabled = !state.gitBusy && state.gitNewBranchName.isNotBlank(), modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp)) {
                        Icon(Icons.Rounded.Add, null); Text("Crear y cambiar a rama")
                    }
                    if (state.gitRemoteBranches.isNotEmpty()) {
                        Text("RAMAS REMOTAS · origin", Modifier.padding(start = 18.dp, top = 8.dp, bottom = 3.dp), fontSize = 10.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        state.gitRemoteBranches.filter { it !in state.gitBranches }.forEach { remote ->
                            Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp), verticalAlignment = Alignment.CenterVertically) {
                                Text("origin/$remote", Modifier.weight(1f), fontSize = 11.sp)
                                TextButton(onClick = { vm.createGitTrackingBranch(remote) }, enabled = !state.gitBusy) {
                                    Text("Vincular", fontSize = 10.sp)
                                }
                            }
                        }
                    }
                    Row(Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
                        Text("HISTORIAL · ÚLTIMOS ${state.gitHistory.size}", Modifier.weight(1f), fontSize = 10.sp, fontWeight = FontWeight.Bold, color = MaterialTheme.colorScheme.onSurfaceVariant)
                        TextButton(onClick = { vm.showGitDiff(false) }) { Text("Diff", fontSize = 10.sp) }
                        TextButton(onClick = { vm.showGitDiff(true) }) { Text("Staged", fontSize = 10.sp) }
                    }
                }
                items(state.gitHistory, key = { it.id }) { commit ->
                    Column(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 7.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(commit.id.take(7), fontSize = 10.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.primary)
                            Text("  ${commit.message}", Modifier.weight(1f), fontSize = 11.sp, fontWeight = FontWeight.Medium)
                        }
                        Text(commit.author, fontSize = 9.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    HorizontalDivider(color = MaterialTheme.colorScheme.outline.copy(alpha = .14f))
                }
                if (state.gitDiff.isNotBlank()) {
                    item {
                        Text("DIFERENCIAS", Modifier.padding(horizontal = 18.dp, vertical = 8.dp), fontSize = 10.sp, fontWeight = FontWeight.Bold)
                        Text(state.gitDiff, Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 5.dp), fontSize = 9.sp, fontFamily = FontFamily.Monospace, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                }
            }
        } else {
            Spacer(Modifier.weight(1f))
        }
    }
    if (confirmClone) {
        AlertDialog(
            onDismissRequest = { confirmClone = false },
            title = { Text("Clonar repositorio") },
            text = { Text("Clonar reemplazará el proyecto local actual de Zor Studio. Asegúrate de haber guardado o exportado tus archivos antes de continuar.") },
            confirmButton = {
                TextButton(onClick = { confirmClone = false; vm.cloneGitRepository() }) {
                    Text("Clonar y reemplazar")
                }
            },
            dismissButton = { TextButton(onClick = { confirmClone = false }) { Text("Cancelar") } }
        )
    }
    branchPendingDelete?.let { branchName ->
        AlertDialog(
            onDismissRequest = { branchPendingDelete = null },
            title = { Text("Eliminar rama") },
            text = { Text("¿Eliminar la rama local '$branchName'? Esta acción no elimina la rama remota.") },
            confirmButton = {
                TextButton(onClick = { vm.deleteGitBranch(branchName); branchPendingDelete = null }) {
                    Text("Eliminar", color = MaterialTheme.colorScheme.error)
                }
            },
            dismissButton = { TextButton(onClick = { branchPendingDelete = null }) { Text("Cancelar") } }
        )
    }
}

@Composable
private fun MoreScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
    ScreenTitle("Más", "Preferencias y guía de Zor")
    GlassCard(state.darkTheme) {
        Row(verticalAlignment = Alignment.CenterVertically) {
            Column(Modifier.weight(1f)) {
                Text("Modo oscuro AMOLED", fontWeight = FontWeight.Medium)
                Text(if (state.darkTheme) "Fondo negro profundo" else "Modo claro cristal", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
            Switch(state.darkTheme, { vm.toggleTheme() })
        }
    }
    GlassCard(state.darkTheme) {
        Text("Tamaño de fuente", fontWeight = FontWeight.Medium)
        Text("${state.fontSize} sp", color = MaterialTheme.colorScheme.onSurfaceVariant)
        Slider(state.fontSize.toFloat(), { vm.setFontSize(it.toInt()) }, valueRange = 11f..24f, steps = 12)
        Text("Indentación: 4 espacios", fontSize = 12.sp)
    }
    GlassCard(state.darkTheme) {
        Text("Guía rápida Zor", fontWeight = FontWeight.SemiBold)
        Text("definir nombre = \"Zor\"\nmostrar nombre\n\ntarea saludar\n    mostrar \"Hola\"\n\nsi condicion\n    mostrar \"Correcto\"\n\nen paralelo\n    hilo uno\n        mostrar \"Trabajo concurrente\"", fontFamily = FontFamily.Monospace, fontSize = 11.sp, lineHeight = 18.sp)
    }
    Text("Zor Studio 3.0 · Creado por A. Vambella Dev", Modifier.padding(20.dp), fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
}

    }