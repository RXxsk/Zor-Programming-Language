package dev.vambella.zorstudio

import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.compose.foundation.background
import androidx.compose.foundation.border
import androidx.compose.foundation.clickable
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
import dev.vambella.zorstudio.ui.theme.glassSurface
import dev.vambella.zorstudio.viewmodel.ZorStudioViewModel

private val PureBlack = Color(0xFF000000)
private val CardBlack = Color(0xFF0B0B0B)
private val RaisedBlack = Color(0xFF141414)
private val White = Color(0xFFFFFFFF)
private val Muted = Color(0xFF929292)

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
                        StudioSection.HOME -> HomeScreen(state, vm)
                        StudioSection.AI -> AiScreen(state.darkTheme) {
                            vm.updateEditor(state.editorText + if (state.editorText.isBlank()) it else "\n$it")
                            vm.setSection(StudioSection.CODE)
                        }
                        StudioSection.EXPLORER -> ExplorerScreen(state, vm)
                        StudioSection.CODE -> EditorScreen(state, vm)
                        StudioSection.TERMINAL -> TerminalScreen(state, vm)
                        StudioSection.GIT -> GitScreen(state, vm)
                        StudioSection.MORE -> MoreScreen(state, vm)
                    }
                }
                StudioNavigation(state.activeSection, vm::setSection)
            }
            if (state.showNewFileDialog) {
                AlertDialog(
                    onDismissRequest = { vm.showCreateDialog(false) },
                    title = { Text("Crear archivo") },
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
                        Button(onClick = vm::createFile, colors = ButtonDefaults.buttonColors(containerColor = White, contentColor = PureBlack)) {
                            Text("Crear archivo")
                        }
                    },
                    dismissButton = { TextButton(onClick = { vm.showCreateDialog(false) }) { Text("Cancelar") } },
                    containerColor = CardBlack,
                    titleContentColor = White,
                    textContentColor = Muted
                )
            }
        }
    }
}

@Composable
private fun StudioHeader(state: StudioUiState) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Surface(shape = RoundedCornerShape(13.dp), color = White, modifier = Modifier.size(40.dp)) {
            Box(contentAlignment = Alignment.Center) {
                Text("Z", color = PureBlack, fontSize = 25.sp, fontWeight = FontWeight.Black)
            }
        }
        Column(Modifier.weight(1f).padding(start = 12.dp), verticalArrangement = Arrangement.spacedBy(1.dp)) {
            Text("ZOR STUDIO", fontSize = 16.sp, fontWeight = FontWeight.ExtraBold, letterSpacing = 1.3.sp, color = White)
            Text("MOBILE DEVELOPMENT ENVIRONMENT", fontSize = 8.sp, color = Muted, letterSpacing = 1.sp)
        }
        Surface(shape = CircleShape, color = RaisedBlack) {
            Row(Modifier.padding(horizontal = 10.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically, horizontalArrangement = Arrangement.spacedBy(5.dp)) {
                Box(Modifier.size(6.dp).background(White, CircleShape))
                Text("LOCAL", fontSize = 9.sp, color = White, fontWeight = FontWeight.Bold, letterSpacing = .8.sp)
            }
        }
        Spacer(Modifier.width(7.dp))
        IconButton(onClick = { /* Search is available in the file explorer. */ }, modifier = Modifier.size(36.dp)) {
            Icon(Icons.Rounded.Search, "Buscar", tint = White, modifier = Modifier.size(21.dp))
        }
    }
}

@Composable
private fun StudioNavigation(active: StudioSection, onSelect: (StudioSection) -> Unit) {
    val items = listOf(
        Triple(StudioSection.HOME, Icons.Rounded.Home, "Inicio"),
        Triple(StudioSection.EXPLORER, Icons.Rounded.FolderOpen, "Archivos"),
        Triple(StudioSection.CODE, Icons.Rounded.Code, "Editor"),
        Triple(StudioSection.TERMINAL, Icons.Rounded.Terminal, "Terminal"),
        Triple(StudioSection.MORE, Icons.Rounded.GridView, "Más")
    )
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp)
            .background(CardBlack, RoundedCornerShape(22.dp))
            .border(1.dp, Color(0xFF202020), RoundedCornerShape(22.dp))
            .padding(horizontal = 5.dp, vertical = 7.dp),
        horizontalArrangement = Arrangement.SpaceEvenly,
        verticalAlignment = Alignment.CenterVertically
    ) {
        items.forEach { (section, icon, label) ->
            val selected = active == section
            Column(
                Modifier.weight(1f).clickable { onSelect(section) }.padding(vertical = 1.dp),
                horizontalAlignment = Alignment.CenterHorizontally,
                verticalArrangement = Arrangement.spacedBy(4.dp)
            ) {
                Surface(
                    shape = RoundedCornerShape(12.dp),
                    color = if (selected) White else Color.Transparent
                ) {
                    Icon(icon, label, tint = if (selected) PureBlack else Muted, modifier = Modifier.padding(horizontal = 14.dp, vertical = 6.dp).size(19.dp))
                }
                Text(label, fontSize = 9.sp, fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
                    color = if (selected) White else Muted)
            }
        }
    }
}

@Composable
private fun ScreenHeading(
    eyebrow: String,
    title: String,
    subtitle: String,
    trailing: @Composable RowScope.() -> Unit = {}
) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 13.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(3.dp)) {
            Text(eyebrow.uppercase(), fontSize = 9.sp, color = Muted, fontWeight = FontWeight.Bold, letterSpacing = 1.5.sp)
            Text(title, fontSize = 25.sp, color = White, fontWeight = FontWeight.Bold, letterSpacing = (-.7).sp)
            Text(subtitle, fontSize = 11.sp, color = Muted)
        }
        trailing()
    }
}

@Composable
private fun StudioCard(
    modifier: Modifier = Modifier,
    padding: PaddingValues = PaddingValues(15.dp),
    content: @Composable ColumnScope.() -> Unit
) {
    Column(
        modifier.fillMaxWidth()
            .padding(horizontal = 14.dp, vertical = 5.dp)
            .background(CardBlack, RoundedCornerShape(18.dp))
            .border(1.dp, Color(0xFF202020), RoundedCornerShape(18.dp))
            .padding(padding),
        content = content
    )
}

@Composable
private fun PrimaryAction(text: String, icon: androidx.compose.ui.graphics.vector.ImageVector, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Button(
        onClick = onClick,
        modifier = modifier.height(48.dp),
        shape = RoundedCornerShape(14.dp),
        colors = ButtonDefaults.buttonColors(containerColor = White, contentColor = PureBlack),
        contentPadding = PaddingValues(horizontal = 15.dp)
    ) {
        Icon(icon, null, modifier = Modifier.size(18.dp))
        Spacer(Modifier.width(7.dp))
        Text(text, fontSize = 12.sp, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun SecondaryAction(text: String, icon: androidx.compose.ui.graphics.vector.ImageVector, onClick: () -> Unit, modifier: Modifier = Modifier) {
    OutlinedButton(
        onClick = onClick,
        modifier = modifier.height(48.dp),
        shape = RoundedCornerShape(14.dp),
        border = androidx.compose.foundation.BorderStroke(1.dp, Color(0xFF444444)),
        colors = ButtonDefaults.outlinedButtonColors(contentColor = White),
        contentPadding = PaddingValues(horizontal = 13.dp)
    ) {
        Icon(icon, null, modifier = Modifier.size(17.dp))
        Spacer(Modifier.width(6.dp))
        Text(text, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun HomeScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenHeading("WORKSPACE", "Tu espacio de código", "Crea, edita y ejecuta proyectos Zor.")
        StudioCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(5.dp)) {
                    Text("PROYECTO ACTUAL", fontSize = 9.sp, color = Muted, fontWeight = FontWeight.Bold, letterSpacing = 1.2.sp)
                    Text("Mi espacio Zor", fontSize = 19.sp, color = White, fontWeight = FontWeight.Bold)
                    Text("Almacenamiento local · Este dispositivo", fontSize = 10.sp, color = Muted)
                }
                Surface(shape = RoundedCornerShape(14.dp), color = RaisedBlack, modifier = Modifier.size(48.dp)) {
                    Box(contentAlignment = Alignment.Center) { Icon(Icons.Rounded.FolderCode, null, tint = White, modifier = Modifier.size(25.dp)) }
                }
            }
            Spacer(Modifier.height(17.dp))
            Row(horizontalArrangement = Arrangement.spacedBy(8.dp)) {
                MetricTile("ARCHIVOS", state.files.size.toString(), Modifier.weight(1f))
                MetricTile("LENGUAJE", "ZOR", Modifier.weight(1f))
                MetricTile("MOTOR", if (state.isRunning) "ACTIVO" else "LOCAL", Modifier.weight(1f))
            }
            Spacer(Modifier.height(15.dp))
            PrimaryAction("Abrir editor", Icons.Rounded.Code, { vm.setSection(StudioSection.CODE) }, Modifier.fillMaxWidth())
        }
        ScreenHeading("ACCIONES RÁPIDAS", "Continúa trabajando", "Herramientas principales")
        Row(Modifier.fillMaxWidth().padding(horizontal = 9.dp), horizontalArrangement = Arrangement.spacedBy(2.dp)) {
            QuickAction("Nuevo archivo", Icons.Rounded.FilePlus2, { vm.showCreateDialog(true) }, Modifier.weight(1f))
            QuickAction("Explorador", Icons.Rounded.FolderOpen, { vm.setSection(StudioSection.EXPLORER) }, Modifier.weight(1f))
            QuickAction("Terminal", Icons.Rounded.Terminal, { vm.setSection(StudioSection.TERMINAL) }, Modifier.weight(1f))
        }
        ScreenHeading("RECIENTES", "Tus archivos", "Acceso rápido a tus documentos")
        if (state.files.isEmpty()) {
            StudioCard { Text("Todavía no hay archivos.", color = Muted, fontSize = 12.sp) }
        } else {
            state.files.take(4).forEach { file ->
                FileCard(file, file.path == state.activePath) {
                    vm.selectFile(file.path)
                    vm.setSection(StudioSection.CODE)
                }
            }
        }
        Spacer(Modifier.height(10.dp))
    }
}

@Composable
private fun MetricTile(label: String, value: String, modifier: Modifier = Modifier) {
    Column(modifier.background(RaisedBlack, RoundedCornerShape(12.dp)).padding(10.dp), verticalArrangement = Arrangement.spacedBy(5.dp)) {
        Text(label, fontSize = 8.sp, color = Muted, fontWeight = FontWeight.Bold, letterSpacing = .8.sp)
        Text(value, fontSize = 13.sp, color = White, fontWeight = FontWeight.Bold)
    }
}

@Composable
private fun QuickAction(label: String, icon: androidx.compose.ui.graphics.vector.ImageVector, onClick: () -> Unit, modifier: Modifier = Modifier) {
    Column(
        modifier.padding(horizontal = 4.dp).background(CardBlack, RoundedCornerShape(16.dp))
            .border(1.dp, Color(0xFF202020), RoundedCornerShape(16.dp))
            .clickable(onClick = onClick).padding(vertical = 15.dp, horizontal = 5.dp),
        horizontalAlignment = Alignment.CenterHorizontally,
        verticalArrangement = Arrangement.spacedBy(8.dp)
    ) {
        Icon(icon, null, tint = White, modifier = Modifier.size(21.dp))
        Text(label, color = White, fontSize = 10.sp, fontWeight = FontWeight.SemiBold)
    }
}

@Composable
private fun FileCard(file: ZorFileNode, selected: Boolean, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 4.dp)
            .background(if (selected) RaisedBlack else CardBlack, RoundedCornerShape(14.dp))
            .border(1.dp, if (selected) Color(0xFF555555) else Color(0xFF202020), RoundedCornerShape(14.dp))
            .clickable(onClick = onClick).padding(horizontal = 14.dp, vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Surface(shape = RoundedCornerShape(10.dp), color = Color(0xFF202020), modifier = Modifier.size(36.dp)) {
            Box(contentAlignment = Alignment.Center) {
                Icon(if (file.path.endsWith(".zor")) Icons.Rounded.Code else Icons.Rounded.InsertDriveFile, null, tint = White, modifier = Modifier.size(19.dp))
            }
        }
        Column(Modifier.weight(1f).padding(start = 11.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(file.name, color = White, fontSize = 12.sp, fontWeight = FontWeight.SemiBold)
            Text(file.path, color = Muted, fontSize = 9.sp)
        }
        if (selected) Surface(shape = CircleShape, color = White, modifier = Modifier.size(7.dp)) {}
        else Icon(Icons.Rounded.ChevronRight, null, tint = Muted, modifier = Modifier.size(18.dp))
    }
}

@Composable
private fun ExplorerScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize()) {
        ScreenHeading("PROJECT FILES", "Explorador", "Archivos guardados en este dispositivo") {
            IconButton(onClick = { vm.showCreateDialog(true) }) {
                Surface(shape = RoundedCornerShape(12.dp), color = White) {
                    Icon(Icons.Rounded.Add, "Nuevo archivo", tint = PureBlack, modifier = Modifier.padding(8.dp).size(19.dp))
                }
            }
        }
        OutlinedTextField(
            value = state.search,
            onValueChange = vm::setSearch,
            modifier = Modifier.fillMaxWidth().padding(horizontal = 14.dp),
            placeholder = { Text("Buscar archivos…", color = Muted) },
            leadingIcon = { Icon(Icons.Rounded.Search, null, tint = Muted) },
            singleLine = true,
            shape = RoundedCornerShape(14.dp),
            colors = OutlinedTextFieldDefaults.colors(
                focusedTextColor = White, unfocusedTextColor = White,
                focusedBorderColor = White, unfocusedBorderColor = Color(0xFF333333),
                cursorColor = White, focusedContainerColor = CardBlack, unfocusedContainerColor = CardBlack
            )
        )
        Row(Modifier.fillMaxWidth().padding(horizontal = 20.dp, vertical = 13.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("ARCHIVOS", color = Muted, fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.2.sp)
            Spacer(Modifier.weight(1f))
            Text("${state.files.size} elementos", color = Muted, fontSize = 10.sp)
        }
        LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
            val filtered = state.files.filter { it.path.contains(state.search, true) }
            items(filtered, key = { it.path }) { file ->
                FileCard(file, file.path == state.activePath) {
                    vm.selectFile(file.path)
                    vm.setSection(StudioSection.CODE)
                }
            }
            if (filtered.isEmpty()) item {
                StudioCard { Text("No se encontraron archivos.", color = Muted, fontSize = 12.sp) }
            }
        }
    }
}

@Composable
private fun EditorScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize()) {
        ScreenHeading("CODE EDITOR", state.activePath.substringAfterLast('/'), "Zor source · UTF-8") {
            IconButton(onClick = vm::undo) { Icon(Icons.Rounded.Undo, "Deshacer", tint = White) }
            IconButton(onClick = vm::redo) { Icon(Icons.Rounded.Redo, "Rehacer", tint = White) }
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp), horizontalArrangement = Arrangement.spacedBy(8.dp)) {
            SecondaryAction("Analizar", Icons.Rounded.BugReport, vm::analyze, Modifier.weight(1f))
            PrimaryAction(if (state.isRunning) "Ejecutando…" else "Ejecutar", Icons.Rounded.PlayArrow, vm::executePreview, Modifier.weight(1f))
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 14.dp, vertical = 8.dp), verticalAlignment = Alignment.CenterVertically) {
            Icon(Icons.Rounded.Code, null, tint = Muted, modifier = Modifier.size(15.dp))
            Text("  ${state.activePath}", color = Muted, fontSize = 10.sp, modifier = Modifier.weight(1f))
            Text("ZOR", color = White, fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.sp)
        }
        Row(
            Modifier.weight(1f).fillMaxWidth().padding(horizontal = 12.dp, vertical = 5.dp)
                .background(CardBlack, RoundedCornerShape(17.dp))
                .border(1.dp, Color(0xFF242424), RoundedCornerShape(17.dp)).padding(12.dp)
        ) {
            val lineCount = state.editorText.count { it == '\n' } + 1
            Column(Modifier.padding(end = 12.dp), horizontalAlignment = Alignment.End) {
                repeat(lineCount.coerceAtMost(400)) {
                    Text((it + 1).toString(), color = Color(0xFF626262), fontSize = state.fontSize.sp,
                        lineHeight = (state.fontSize + 8).sp, fontFamily = FontFamily.Monospace)
                }
            }
            var previous by remember(state.activePath) { mutableStateOf(state.editorText) }
            BasicTextField(
                value = state.editorText,
                onValueChange = { incoming ->
                    val old = previous
                    val newlineAdded = incoming.length == old.length + 1 &&
                        incoming.count { it == '\n' } == old.count { it == '\n' } + 1
                    val cursor = incoming.lastIndexOf('\n')
                    val priorLine = if (cursor > 0) incoming.substring(0, cursor).substringAfterLast('\n') else ""
                    val next = if (newlineAdded && priorLine.trimEnd().endsWith(":"))
                        incoming.substring(0, cursor + 1) + "    " + incoming.substring(cursor + 1) else incoming
                    previous = next
                    vm.updateEditor(next)
                },
                modifier = Modifier.fillMaxSize(),
                textStyle = TextStyle(color = White, fontFamily = FontFamily.Monospace, fontSize = state.fontSize.sp, lineHeight = (state.fontSize + 8).sp),
                visualTransformation = ZorSyntaxTransformation(),
                keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None, keyboardType = KeyboardType.Ascii),
                decorationBox = { inner ->
                    Box {
                        if (state.editorText.isEmpty()) Text("# Escribe tu programa Zor…", color = Color(0xFF666666), fontFamily = FontFamily.Monospace)
                        inner()
                    }
                }
            )
        }
        Row(Modifier.fillMaxWidth().padding(horizontal = 17.dp, vertical = 6.dp), verticalAlignment = Alignment.CenterVertically) {
            Text("UTF-8", color = Muted, fontSize = 9.sp)
            Spacer(Modifier.weight(1f))
            Text("${state.editorText.length} caracteres", color = Muted, fontSize = 9.sp)
            Spacer(Modifier.width(12.dp))
            Text("${state.editorText.count { it == '\n' } + 1} líneas", color = Muted, fontSize = 9.sp)
        }
    }
}

@Composable
private fun AiScreen(dark: Boolean, onInsert: (String) -> Unit) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenHeading("ZOR ASSIST", "Asistente de código", "Herramientas y plantillas integradas")
        StudioCard {
            Surface(shape = RoundedCornerShape(13.dp), color = White, modifier = Modifier.size(42.dp)) {
                Box(contentAlignment = Alignment.Center) { Icon(Icons.Rounded.AutoAwesome, null, tint = PureBlack) }
            }
            Spacer(Modifier.height(10.dp))
            Text("Biblioteca de ejemplos", color = White, fontSize = 16.sp, fontWeight = FontWeight.Bold)
            Text("Plantillas locales para acelerar el inicio de tus programas. No se envía código a servicios externos.", color = Muted, fontSize = 11.sp)
        }
        val snippets = listOf(
            "Saludo inicial" to "definir mensaje = \"Hola desde Zor\"\nmostrar mensaje",
            "Tarea" to "tarea saludar\n    mostrar \"Hola desde Zor\"",
            "Condición" to "si verdadero\n    mostrar \"Condición válida\"",
            "Concurrencia" to "en paralelo\n    hilo primero\n        mostrar \"Hilo 1\""
        )
        snippets.forEach { (title, code) ->
            StudioCard {
                Row(verticalAlignment = Alignment.CenterVertically) {
                    Text(title, color = White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                    Text("ZOR", color = Muted, fontSize = 9.sp, fontWeight = FontWeight.Bold)
                }
                Text(code, fontFamily = FontFamily.Monospace, fontSize = 11.sp, color = Color(0xFFCACACA), lineHeight = 18.sp)
                TextButton(onClick = { onInsert(code) }) { Text("Insertar en el editor", color = White) }
            }
        }
    }
}

@Composable
private fun TerminalScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    var command by remember { mutableStateOf("") }
    Column(Modifier.fillMaxSize()) {
        ScreenHeading("CONSOLE", "Terminal", "Runtime Zor · ejecución local") {
            IconButton(onClick = { vm.runCommand("clear") }) { Icon(Icons.Rounded.DeleteSweep, "Limpiar terminal", tint = White) }
        }
        Column(
            Modifier.weight(1f).fillMaxWidth().padding(horizontal = 14.dp, vertical = 5.dp)
                .background(CardBlack, RoundedCornerShape(18.dp))
                .border(1.dp, Color(0xFF242424), RoundedCornerShape(18.dp)).padding(13.dp)
        ) {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Box(Modifier.size(7.dp).background(White, CircleShape))
                Text("  ZOR LOCAL SHELL", color = Muted, fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.sp)
                Spacer(Modifier.weight(1f))
                Text("READY", color = White, fontSize = 9.sp, fontWeight = FontWeight.Bold)
            }
            HorizontalDivider(Modifier.padding(vertical = 10.dp), color = Color(0xFF252525))
            LazyColumn(Modifier.weight(1f), reverseLayout = false) {
                items(state.terminal) { line ->
                    Text(line.text, color = if (line.error) Color(0xFFFF8585) else Color(0xFFE5E5E5),
                        fontFamily = FontFamily.Monospace, fontSize = 11.sp, lineHeight = 17.sp,
                        modifier = Modifier.padding(vertical = 3.dp))
                }
                if (state.terminal.isEmpty()) item {
                    Text("Escribe ayuda para consultar los comandos disponibles.", color = Muted, fontSize = 11.sp)
                }
            }
            Row(
                Modifier.fillMaxWidth().background(RaisedBlack, RoundedCornerShape(13.dp)).padding(start = 12.dp, end = 5.dp),
                verticalAlignment = Alignment.CenterVertically
            ) {
                Text("›", color = White, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                BasicTextField(
                    value = command, onValueChange = { command = it },
                    modifier = Modifier.weight(1f).padding(horizontal = 9.dp, vertical = 13.dp),
                    textStyle = TextStyle(color = White, fontFamily = FontFamily.Monospace, fontSize = 12.sp),
                    singleLine = true,
                    decorationBox = { inner -> Box { if (command.isEmpty()) Text("Escribe un comando…", color = Muted, fontSize = 12.sp); inner() } }
                )
                IconButton(onClick = { vm.runCommand(command); command = "" }) {
                    Icon(Icons.Rounded.Send, "Enviar comando", tint = White)
                }
            }
        }
        Spacer(Modifier.height(8.dp))
    }
}

@Composable
private fun GitScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize()) {
        ScreenHeading("VERSION CONTROL", "Git", "Estado de los archivos del proyecto")
        StudioCard {
            Surface(shape = RoundedCornerShape(12.dp), color = RaisedBlack, modifier = Modifier.size(42.dp)) {
                Box(contentAlignment = Alignment.Center) { Icon(Icons.Rounded.AccountTree, null, tint = White) }
            }
            Spacer(Modifier.height(10.dp))
            Text("Integración Git pendiente", color = White, fontSize = 15.sp, fontWeight = FontWeight.Bold)
            Text("Esta vista muestra los archivos locales. Todavía no ejecuta clone, commit, push ni pull; no simula operaciones Git.", color = Muted, fontSize = 11.sp, lineHeight = 17.sp)
        }
        LazyColumn(Modifier.weight(1f).fillMaxWidth()) {
            items(state.files, key = { it.path }) { file ->
                FileCard(file, false) { vm.selectFile(file.path); vm.setSection(StudioSection.CODE) }
            }
        }
    }
}

@Composable
private fun MoreScreen(state: StudioUiState, vm: ZorStudioViewModel) {
    Column(Modifier.fillMaxSize().verticalScroll(rememberScrollState())) {
        ScreenHeading("PREFERENCES", "Más herramientas", "Personaliza tu entorno de trabajo")
        StudioCard {
            Row(verticalAlignment = Alignment.CenterVertically) {
                Column(Modifier.weight(1f), verticalArrangement = Arrangement.spacedBy(4.dp)) {
                    Text("Tema AMOLED", color = White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
                    Text("Negro puro y controles blancos", color = Muted, fontSize = 10.sp)
                }
                Switch(
                    checked = state.darkTheme,
                    onCheckedChange = { vm.toggleTheme() },
                    colors = SwitchDefaults.colors(checkedThumbColor = PureBlack, checkedTrackColor = White,
                        uncheckedThumbColor = White, uncheckedTrackColor = Color(0xFF555555))
                )
            }
        }
        StudioCard {
            Text("Tamaño del editor", color = White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            Text("${state.fontSize} sp", color = Muted, fontSize = 11.sp)
            Slider(
                value = state.fontSize.toFloat(), onValueChange = { vm.setFontSize(it.toInt()) },
                valueRange = 11f..24f, steps = 12,
                colors = SliderDefaults.colors(thumbColor = White, activeTrackColor = White, inactiveTrackColor = Color(0xFF444444))
            )
            Text("Indentación automática: 4 espacios", color = Muted, fontSize = 10.sp)
        }
        StudioCard {
            Text("Herramientas", color = White, fontSize = 13.sp, fontWeight = FontWeight.SemiBold)
            SettingsRow(Icons.Rounded.AutoAwesome, "Biblioteca de ejemplos", "Plantillas y fragmentos") { vm.setSection(StudioSection.AI) }
            SettingsRow(Icons.Rounded.AccountTree, "Control de versiones", "Estado Git del proyecto") { vm.setSection(StudioSection.GIT) }
            SettingsRow(Icons.Rounded.FolderOpen, "Explorador de archivos", "Abrir y organizar archivos") { vm.setSection(StudioSection.EXPLORER) }
        }
        StudioCard {
            Text("ZOR STUDIO", color = White, fontSize = 11.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.2.sp)
            Text("Entorno de desarrollo móvil para el lenguaje Zor.", color = Muted, fontSize = 10.sp)
            Text("Motor local · AMOLED · Android", color = Muted, fontSize = 9.sp)
        }
        Spacer(Modifier.height(12.dp))
    }
}

@Composable
private fun SettingsRow(icon: androidx.compose.ui.graphics.vector.ImageVector, title: String, subtitle: String, onClick: () -> Unit) {
    Row(
        Modifier.fillMaxWidth().clickable(onClick = onClick).padding(vertical = 12.dp),
        verticalAlignment = Alignment.CenterVertically
    ) {
        Icon(icon, null, tint = White, modifier = Modifier.size(19.dp))
        Column(Modifier.weight(1f).padding(start = 12.dp), verticalArrangement = Arrangement.spacedBy(2.dp)) {
            Text(title, color = White, fontSize = 11.sp, fontWeight = FontWeight.SemiBold)
            Text(subtitle, color = Muted, fontSize = 9.sp)
        }
        Icon(Icons.Rounded.ChevronRight, null, tint = Muted, modifier = Modifier.size(17.dp))
    }
}
