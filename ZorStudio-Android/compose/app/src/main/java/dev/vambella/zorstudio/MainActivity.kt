package dev.vambella.zorstudio

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.lazy.LazyColumn
import androidx.compose.foundation.lazy.items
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
                        StudioSection.AI -> AiScreen(state.darkTheme, onInsert = { vm.updateEditor(state.editorText + "\n" + it); vm.setSection(StudioSection.CODE) })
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
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Box(Modifier.size(44.dp).background(Color.White, RoundedCornerShape(14.dp)), contentAlignment = Alignment.Center) {
            Icon(Icons.Rounded.Code, null, tint = Color.Black, modifier = Modifier.size(25.dp))
        }
        Column(Modifier.weight(1f).padding(start = 12.dp)) {
            Text("ZOR STUDIO", fontSize = 14.sp, fontWeight = FontWeight.Black, letterSpacing = 1.4.sp)
            Text("Entorno de desarrollo", fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        Surface(shape = CircleShape, color = MaterialTheme.colorScheme.surfaceVariant) {
            Row(Modifier.padding(horizontal = 11.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(6.dp).background(MaterialTheme.colorScheme.onBackground, CircleShape))
                Spacer(Modifier.width(6.dp))
                Text("ANDROID", fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.sp)
            }
        }
    }
}

@Composable
private fun FloatingNavigation(active: StudioSection, onSelect: (StudioSection) -> Unit, dark: Boolean) {
    val entries = listOf(
        Triple(StudioSection.EXPLORER, Icons.Rounded.Home, "Inicio"),
        Triple(StudioSection.CODE, Icons.Rounded.Code, "Editor"),
        Triple(StudioSection.TERMINAL, Icons.Rounded.Terminal, "Terminal"),
        Triple(StudioSection.GIT, Icons.Rounded.AccountTree, "Git"),
        Triple(StudioSection.AI, Icons.Rounded.AutoAwesome, "IA"),
        Triple(StudioSection.MORE, Icons.Rounded.Tune, "Más")
    )
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 8.dp)
            .glassSurface(dark, 22).padding(horizontal = 5.dp, vertical = 7.dp),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically
    ) {
        entries.forEach { (section, icon, label) ->
            val selected = active == section
            Column(
                Modifier.weight(1f).clickable { onSelect(section) }.padding(vertical = 3.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Box(
                    Modifier.height(30.dp).width(52.dp)
                        .background(if (selected) Color.White else Color.Transparent, RoundedCornerShape(11.dp)),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(icon, null, tint = if (selected) Color.Black else MaterialTheme.colorScheme.onSurfaceVariant, modifier = Modifier.size(19.dp))
                }
                Text(label, fontSize = 9.sp, fontWeight = if (selected) FontWeight.Bold else FontWeight.Normal,
                    color = if (selected) MaterialTheme.colorScheme.onBackground else MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
}

@Composable
private fun ScreenTitle(title: String, subtitle: String, trailing: @Composable RowScope.() -> Unit = {}) {
    Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 14.dp), verticalAlignment = Alignment.CenterVertically) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
            Text(title, fontSize = 24.sp, fontWeight = FontWeight.Bold, letterSpacing = (-0.6).sp)
            Text(subtitle, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        trailing()
    }
}

@Composable
private fun GlassCard(dark: Boolean, modifier: Modifier = Modifier, content: @Composable ColumnScope.() -> Unit) {
    Column(
        modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 6.dp)
            .glassSurface(dark, 18).padding(16.dp),
        verticalArrangement = Arrangement.spacedBy(8.dp),
        content = content
    )
}

@Composable
private fun ExplorerScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize()) {
        ScreenTitle("Tu espacio de trabajo", "Proyectos locales · Lenguaje Zor") {
            IconButton(onClick = { vm.showCreateDialog(true) }) {
                Icon(Icons.Rounded.Add, "Nuevo archivo", tint = MaterialTheme.colorScheme.onBackground)
            }
        }
        GlassCard(state.darkTheme, Modifier.padding(horizontal = 2.dp)) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(
                    Modifier.size(44.dp).background(Color.White, RoundedCornerShape(13.dp)),
                    contentAlignment = Alignment.Center
                ) {
                    Icon(Icons.Rounded.FolderOpen, null, tint = Color.Black, modifier = Modifier.size(23.dp))
                }
                Column(Modifier.weight(1f).padding(start = 12.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                    Text("Proyecto actual", fontSize = 14.sp, fontWeight = FontWeight.Bold)
                    Text("Almacenamiento privado del dispositivo", fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                }
                Surface(shape = RoundedCornerShape(8.dp), color = MaterialTheme.colorScheme.surfaceVariant) {
                    Text("LOCAL", Modifier.padding(horizontal = 9.dp, vertical = 6.dp), fontSize = 9.sp, fontWeight = FontWeight.Bold)
                }
            }
            Row(Modifier.fillMaxWidth(), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Column(Modifier.weight(1f).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(12.dp)).padding(11.dp)) {
                    Text(state.files.size.toString(), fontSize = 17.sp, fontWeight = FontWeight.Bold)
                    Text("ARCHIVOS", fontSize = 8.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, fontWeight = FontWeight.Bold)
                }
                Column(Modifier.weight(1f).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(12.dp)).padding(11.dp)) {
                    Text("ZOR", fontSize = 17.sp, fontWeight = FontWeight.Bold)
                    Text("LENGUAJE", fontSize = 8.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, fontWeight = FontWeight.Bold)
                }
                Column(Modifier.weight(1f).background(MaterialTheme.colorScheme.surfaceVariant, RoundedCornerShape(12.dp)).padding(11.dp)) {
                    Text("LOCAL", fontSize = 17.sp, fontWeight = FontWeight.Bold)
                    Text("MOTOR", fontSize = 8.sp, color = MaterialTheme.colorScheme.onSurfaceVariant, fontWeight = FontWeight.Bold)
                }
            }
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                Button(
                    onClick = { vm.showCreateDialog(true) },
                    modifier = Modifier.weight(1f).height(46.dp),
                    shape = RoundedCornerShape(13.dp),
                    colors = ButtonDefaults.buttonColors(containerColor = Color.White, contentColor = Color.Black)
                ) {
                    Icon(Icons.Rounded.Add, null, modifier = Modifier.size(17.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Nuevo archivo", fontSize = 11.sp, fontWeight = FontWeight.Bold)
                }
                OutlinedButton(
                    onClick = { vm.setSection(StudioSection.CODE) },
                    modifier = Modifier.weight(1f).height(46.dp),
                    shape = RoundedCornerShape(13.dp),
                    border = androidx.compose.foundation.BorderStroke(1.dp, MaterialTheme.colorScheme.outline)
                ) {
                    Icon(Icons.Rounded.Code, null, modifier = Modifier.size(17.dp))
                    Spacer(Modifier.width(6.dp))
                    Text("Abrir editor", fontSize = 11.sp)
                }
            }
        }
        OutlinedTextField(
            value = state.search,
            onValueChange = vm::setSearch,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp),
            placeholder = { Text("Buscar archivos del proyecto", fontSize = 12.sp) },
            leadingIcon = { Icon(Icons.Rounded.Search, null) },
            singleLine = true,
            shape = RoundedCornerShape(14.dp)
        )
        Row(
            Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 5.dp),
            verticalAlignment = Alignment.CenterVertically
        ) {
            Text("Archivos del proyecto", fontSize = 14.sp, fontWeight = FontWeight.Bold)
            Spacer(Modifier.weight(1f))
            Text(state.files.size.toString() + " elementos", fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
        }
        LazyColumn(
            Modifier.weight(1f).fillMaxWidth(),
            contentPadding = PaddingValues(horizontal = 14.dp, vertical = 5.dp),
            verticalArrangement = Arrangement.spacedBy(7.dp)
        ) {
            val filtered = state.files.filter { it.path.contains(state.search, true) }
            items(filtered, key = { it.path }) { file ->
                Row(
                    Modifier.fillMaxWidth()
                        .glassSurface(state.darkTheme, 14)
                        .clickable { vm.selectFile(file.path); vm.setSection(StudioSection.CODE) }
                        .padding(horizontal = 12.dp, vertical = 11.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Box(
                        Modifier.size(36.dp).background(
                            if (file.path.endsWith(".zor")) Color.White else MaterialTheme.colorScheme.surfaceVariant,
                            RoundedCornerShape(10.dp)
                        ),
                        contentAlignment = Alignment.Center
                    ) {
                        Icon(
                            if (file.path.endsWith(".zor")) Icons.Rounded.Code else Icons.Rounded.InsertDriveFile,
                            null,
                            tint = if (file.path.endsWith(".zor")) Color.Black else MaterialTheme.colorScheme.onSurface,
                            modifier = Modifier.size(18.dp)
                        )
                    }
                    Column(Modifier.weight(1f).padding(start = 11.dp), verticalArrangement = Arrangement.spacedBy(3.dp)) {
                        Text(file.name, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
                        Text(file.path, fontSize = 10.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
                    }
                    Icon(Icons.Rounded.ChevronRight, null, tint = MaterialTheme.colorScheme.onSurfaceVariant)
                }
            }
            if (filtered.isEmpty()) {
                item { Text("No hay archivos que coincidan con la búsqueda.", Modifier.padding(18.dp), color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 12.sp) }
            }
        }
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
        Button(onClick = vm::executePreview, modifier = Modifier.weight(1.2f)) { Icon(Icons.Rounded.PlayArrow, null); Text("Ejecutar Zor") }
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
    }
}

@Composable
private fun AiScreen(dark: Boolean, onInsert: (String) -> Unit) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
    ScreenTitle("Asistente Zor", "Ayuda local · sin conexión a un modelo IA")
    GlassCard(dark) {
        Icon(Icons.Rounded.AutoAwesome, null)
        Text("Asistente de sintaxis", fontWeight = FontWeight.SemiBold)
        Text("Estas plantillas son ejemplos locales. La generación mediante IA se conectará cuando configuremos un proveedor seguro.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    val snippets = listOf(
        "Plantilla de tarea" to "tarea saludar\n    mostrar \"Hola desde Zor\"",
        "Validar indentación" to "si verdadero\n    mostrar \"Indentación de cuatro espacios\"",
        "Plantilla concurrente" to "en paralelo\n    hilo primero\n        mostrar \"Hilo 1\""
    )
    snippets.forEach { (title, code) ->
        GlassCard(dark) {
            Text(title, fontWeight = FontWeight.Medium)
            Text(code, fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            TextButton(onClick = { onInsert(code) }) { Text("Insertar en el editor") }
        }
    }
    }
}

@Composable
private fun TerminalScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize()) {
    ScreenTitle("Terminal", "Consola local · zorc aún no está integrado")
    Column(Modifier.weight(1f).fillMaxWidth().padding(horizontal = 14.dp).glassSurface(state.darkTheme, 16).padding(12.dp)) {
        LazyColumn(Modifier.weight(1f), reverseLayout = false) {
            items(state.terminal) { line ->
                Text(line.text, color = if (line.error) MaterialTheme.colorScheme.error else MaterialTheme.colorScheme.onBackground, fontFamily = FontFamily.Monospace, fontSize = 11.sp, modifier = Modifier.padding(vertical = 3.dp))
            }
            if (state.terminal.isEmpty()) item { Text("Escribe ayuda para ver los comandos disponibles.", color = MaterialTheme.colorScheme.onSurfaceVariant, fontSize = 12.sp) }
        }
        var command by remember { mutableStateOf("") }
        Row(verticalAlignment = Alignment.CenterVertically) {
            OutlinedTextField(command, { command = it }, Modifier.weight(1f), singleLine = true, placeholder = { Text("Comando…") })
            IconButton(onClick = { vm.runCommand(command); command = "" }) { Icon(Icons.Rounded.Send, "Enviar comando") }
        }
    }
    }
}

@Composable
private fun GitScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize()) {
    ScreenTitle("Control de versiones", "Estado de integración")
    GlassCard(state.darkTheme) {
        Text("Git no está conectado", fontWeight = FontWeight.SemiBold)
        Text("Los archivos viven en el almacenamiento privado de la aplicación. Esta pantalla no crea commits ni modifica repositorios.", fontSize = 12.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
    }
    LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
        items(state.files) { file ->
            Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 9.dp), verticalAlignment = Alignment.CenterVertically) {
                Icon(Icons.Rounded.InsertDriveFile, null, modifier = Modifier.size(18.dp))
                Text(file.path, Modifier.weight(1f).padding(start = 10.dp), fontSize = 12.sp)
                Text("LOCAL", fontSize = 9.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
            }
        }
    }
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
                Text(if (state.darkTheme) "AMOLED negro puro" else "Blanco monocromático", fontSize = 11.sp, color = MaterialTheme.colorScheme.onSurfaceVariant)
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