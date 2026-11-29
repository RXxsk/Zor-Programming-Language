package dev.vambella.zorstudio

import android.content.Intent
import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.height
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.shape.CircleShape
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Add
import androidx.compose.material.icons.rounded.Check
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.HelpOutline
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material.icons.rounded.Terminal
import androidx.compose.material.icons.rounded.WarningAmber
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.Divider
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
import androidx.compose.material3.OutlinedTextField
import androidx.compose.material3.Scaffold
import androidx.compose.material3.Surface
import androidx.compose.material3.Text
import androidx.compose.material3.TextButton
import androidx.compose.material3.darkColorScheme
import androidx.compose.runtime.Composable
import androidx.compose.runtime.getValue
import androidx.compose.runtime.mutableStateOf
import androidx.compose.runtime.remember
import androidx.compose.runtime.saveable.rememberSaveable
import androidx.compose.runtime.setValue
import androidx.compose.ui.Alignment
import androidx.compose.ui.Modifier
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.SolidColor
import androidx.compose.ui.text.TextRange
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.text.input.KeyboardOptions
import androidx.compose.ui.text.input.TextFieldValue
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.platform.LocalContext
import java.io.IOException

private val AppBackground = Color(0xFF0B0F15)
private val SurfaceOne = Color(0xFF121923)
private val SurfaceTwo = Color(0xFF192331)
private val EditorBackground = Color(0xFF0E141D)
private val AccentBlue = Color(0xFF82B4FF)
private val PrimaryText = Color(0xFFE8EEF7)
private val SecondaryText = Color(0xFF91A0B4)
private val BorderColor = Color(0xFF273447)
private val SuccessColor = Color(0xFF75D6A0)
private val ErrorColor = Color(0xFFFF9B91)
private const val StarterCode = "# Mi primer programa en Zor\n\ndefinir mensaje = \"Hola desde Zor Studio\"\nmostrar mensaje\n"

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { ZorStudioApp() }
    }
}

@Composable
private fun ZorStudioApp() {
    val context = LocalContext.current
    var editor by rememberSaveable(stateSaver = TextFieldValue.Saver) { mutableStateOf(TextFieldValue(StarterCode)) }
    var fileName by rememberSaveable { mutableStateOf("programa.zor") }
    var currentUriText by rememberSaveable { mutableStateOf<String?>(null) }
    var dirty by rememberSaveable { mutableStateOf(false) }
    var status by rememberSaveable { mutableStateOf("Listo · Proyecto local") }
    var showHelp by rememberSaveable { mutableStateOf(false) }
    var showFind by rememberSaveable { mutableStateOf(false) }
    var showDiscardDialog by rememberSaveable { mutableStateOf(false) }
    var pendingAction by rememberSaveable { mutableStateOf("new") }
    var findQuery by rememberSaveable { mutableStateOf("") }
    var findMessage by rememberSaveable { mutableStateOf("") }
    var activePanel by rememberSaveable { mutableStateOf("output") }
    var panelVisible by rememberSaveable { mutableStateOf(true) }
    var diagnostics by rememberSaveable { mutableStateOf(listOf<String>()) }

    val createDocument = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        if (uri != null) {
            try {
                context.contentResolver.openOutputStream(uri, "wt")?.bufferedWriter()?.use { it.write(editor.text) }
                    ?: throw IOException("El proveedor no permitió escribir el documento.")
                var persistent = false
                try {
                    context.contentResolver.takePersistableUriPermission(
                        uri,
                        Intent.FLAG_GRANT_READ_URI_PERMISSION or Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                    )
                    persistent = true
                } catch (_: SecurityException) {
                    // El documento se guardó; si el proveedor no ofrece acceso persistente,
                    // se volverá a solicitar mediante el selector en la siguiente sesión.
                }
                currentUriText = if (persistent) uri.toString() else null
                fileName = displayName(uri) ?: "programa.zor"
                dirty = false
                status = if (persistent) "Guardado correctamente" else "Guardado · acceso temporal del proveedor"
            } catch (error: Exception) {
                status = "Error al guardar: ${error.localizedMessage ?: "operación no disponible"}"
            }
        }
    }

    val openDocument = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            try {
                try {
                    context.contentResolver.takePersistableUriPermission(uri, Intent.FLAG_GRANT_READ_URI_PERMISSION)
                } catch (_: SecurityException) {
                    // El permiso temporal concedido por el selector es suficiente para esta sesión.
                }
                val text = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
                    ?: throw IOException("El proveedor no permitió leer el documento.")
                editor = TextFieldValue(text)
                fileName = displayName(uri) ?: "programa.zor"
                // ACTION_OPEN_DOCUMENT concede lectura. Guardar abrirá el selector Save As,
                // evitando asumir un permiso de escritura que Android no concedió.
                currentUriText = null
                dirty = false
                diagnostics = emptyList()
                status = "Abierto · guardar creará una copia editable"
            } catch (error: Exception) {
                status = "Error al abrir: ${error.localizedMessage ?: "operación no disponible"}"
            }
        }
    }

    fun saveDocument() {
        val uri = currentUriText?.let(Uri::parse)
        if (uri == null) {
            createDocument.launch(if (fileName.endsWith(".zor")) fileName else "$fileName.zor")
            return
        }
        try {
            context.contentResolver.openOutputStream(uri, "wt")?.bufferedWriter()?.use { it.write(editor.text) }
                ?: throw IOException("El proveedor no permitió escribir el documento.")
            dirty = false
            status = "Todos los cambios están guardados"
        } catch (error: Exception) {
            currentUriText = null
            status = "No se pudo sobrescribir · usa Guardar como"
        }
    }

    fun requestAction(action: String) {
        if (dirty) {
            pendingAction = action
            showDiscardDialog = true
        } else if (action == "new") {
            editor = TextFieldValue("")
            fileName = "programa.zor"
            currentUriText = null
            diagnostics = emptyList()
            status = "Nuevo archivo · sin guardar"
        } else {
            openDocument.launch(arrayOf("*/*"))
        }
    }

    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = AccentBlue,
            onPrimary = Color(0xFF07182D),
            background = AppBackground,
            surface = SurfaceOne,
            surfaceVariant = SurfaceTwo,
            onBackground = PrimaryText,
            onSurface = PrimaryText,
            onSurfaceVariant = SecondaryText
        )
    ) {
        Scaffold(
            containerColor = AppBackground,
            contentWindowInsets = WindowInsets(0, 0, 0, 0),
            bottomBar = {
                Surface(color = SurfaceOne, tonalElevation = 4.dp) {
                    Row(
                        modifier = Modifier.fillMaxWidth()
                            .windowInsetsPadding(WindowInsets.navigationBars)
                            .padding(horizontal = 16.dp, vertical = 9.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically, modifier = Modifier.weight(1f)) {
                            Box(Modifier.size(7.dp).background(if (dirty) AccentBlue else SuccessColor, CircleShape))
                            Text(
                                status,
                                modifier = Modifier.padding(start = 8.dp),
                                color = SecondaryText,
                                fontSize = 11.sp,
                                maxLines = 1
                            )
                        }
                        Text("${editor.text.lines().size} líneas", color = SecondaryText, fontSize = 11.sp)
                    }
                }
            }
        ) { scaffoldPadding ->
            Column(
                modifier = Modifier.fillMaxSize()
                    .padding(scaffoldPadding)
                    .windowInsetsPadding(WindowInsets.statusBars)
                    .imePadding()
            ) {
                // Cabecera de producto
                Row(
                    modifier = Modifier.fillMaxWidth().padding(start = 16.dp, end = 16.dp, top = 12.dp, bottom = 10.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Surface(color = AccentBlue.copy(alpha = 0.14f), shape = RoundedCornerShape(12.dp)) {
                        Icon(Icons.Rounded.Code, contentDescription = "Zor Studio", tint = AccentBlue, modifier = Modifier.padding(10.dp).size(25.dp))
                    }
                    Column(Modifier.weight(1f).padding(start = 11.dp)) {
                        Text("Zor Studio", color = PrimaryText, fontSize = 20.sp, fontWeight = FontWeight.Bold)
                        Text("ANDROID IDE", color = SecondaryText, fontSize = 9.sp, letterSpacing = 1.8.sp, fontWeight = FontWeight.SemiBold)
                    }
                    Surface(color = SurfaceTwo, shape = RoundedCornerShape(9.dp)) {
                        Row(Modifier.padding(horizontal = 10.dp, vertical = 7.dp), verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(6.dp).background(SuccessColor, CircleShape))
                            Text(" Proyecto", color = SecondaryText, fontSize = 11.sp)
                        }
                    }
                }

                // Acciones principales con desplazamiento horizontal para teléfonos estrechos.
                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 5.dp),
                    horizontalArrangement = Arrangement.spacedBy(7.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    FilledTonalButton(
                        onClick = { requestAction("new") },
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                    ) {
                        Icon(Icons.Rounded.Add, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text("Nuevo", fontSize = 12.sp)
                    }
                    OutlinedButton(
                        onClick = { requestAction("open") },
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                    ) {
                        Icon(Icons.Rounded.FolderOpen, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text("Abrir", fontSize = 12.sp)
                    }
                    Button(
                        onClick = { saveDocument() },
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                    ) {
                        Icon(Icons.Rounded.Save, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text("Guardar", fontSize = 12.sp)
                    }
                    OutlinedButton(
                        onClick = {
                            diagnostics = checkIndentation(editor.text)
                            activePanel = "problems"
                            panelVisible = true
                            status = if (diagnostics.isEmpty()) "Análisis básico completado · sin problemas de indentación"
                                else "${diagnostics.size} problema(s) de indentación"
                        },
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                    ) {
                        Icon(Icons.Rounded.Check, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text("Analizar", fontSize = 12.sp)
                    }
                    OutlinedButton(
                        onClick = { showFind = true },
                        contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 12.dp, vertical = 8.dp)
                    ) {
                        Icon(Icons.Rounded.Search, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text("Buscar", fontSize = 12.sp)
                    }
                }

                // Ruta y pestaña del documento
                Surface(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 7.dp),
                    color = SurfaceOne,
                    shape = RoundedCornerShape(topStart = 12.dp, topEnd = 12.dp),
                    border = androidx.compose.foundation.BorderStroke(1.dp, BorderColor)
                ) {
                    Column {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(horizontal = 13.dp, vertical = 10.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Icon(Icons.Rounded.FolderOpen, contentDescription = null, tint = SecondaryText, modifier = Modifier.size(15.dp))
                            Text("  PROYECTO  /  ", color = SecondaryText, fontSize = 9.sp, fontWeight = FontWeight.Bold, letterSpacing = 1.sp)
                            Text("ZorWorkspace", color = PrimaryText, fontSize = 11.sp)
                        }
                        Divider(color = BorderColor)
                        Row(
                            modifier = Modifier.fillMaxWidth().background(EditorBackground).padding(horizontal = 14.dp, vertical = 11.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            Box(Modifier.size(7.dp).background(AccentBlue, CircleShape))
                            Text(fileName, color = PrimaryText, fontSize = 12.sp, modifier = Modifier.padding(start = 9.dp).weight(1f))
                            if (dirty) Text("●", color = AccentBlue, fontSize = 12.sp)
                            Text("  ZOR  ", color = AccentBlue, fontSize = 9.sp, fontWeight = FontWeight.Bold)
                        }
                    }
                }

                // Área principal del editor
                Surface(
                    modifier = Modifier.fillMaxWidth().weight(1f).padding(horizontal = 12.dp),
                    color = EditorBackground,
                    shape = RoundedCornerShape(12.dp),
                    border = androidx.compose.foundation.BorderStroke(1.dp, BorderColor)
                ) {
                    Box(Modifier.fillMaxSize().padding(horizontal = 14.dp, vertical = 12.dp)) {
                        BasicTextField(
                            value = editor,
                            onValueChange = {
                                editor = it
                                dirty = true
                                status = "Modificado · cambios sin guardar"
                            },
                            modifier = Modifier.fillMaxSize(),
                            textStyle = TextStyle(
                                color = PrimaryText,
                                fontFamily = FontFamily.Monospace,
                                fontSize = 14.sp,
                                lineHeight = 22.sp
                            ),
                            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.None),
                            cursorBrush = SolidColor(AccentBlue),
                            decorationBox = { innerTextField ->
                                Box {
                                    if (editor.text.isEmpty()) {
                                        Text("Escribe tu código Zor aquí…", color = SecondaryText, fontFamily = FontFamily.Monospace, fontSize = 14.sp)
                                    }
                                    innerTextField()
                                }
                            }
                        )
                    }
                }

                // Panel inferior de salida y diagnóstico
                Surface(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 12.dp, vertical = 7.dp),
                    color = SurfaceOne,
                    shape = RoundedCornerShape(12.dp),
                    border = androidx.compose.foundation.BorderStroke(1.dp, BorderColor)
                ) {
                    Column {
                        Row(
                            modifier = Modifier.fillMaxWidth().padding(start = 13.dp, end = 8.dp, top = 7.dp, bottom = 7.dp),
                            verticalAlignment = Alignment.CenterVertically
                        ) {
                            PanelTab("SALIDA", activePanel == "output") {
                                activePanel = "output"; panelVisible = true
                            }
                            PanelTab("PROBLEMAS", activePanel == "problems", diagnostics.size) {
                                activePanel = "problems"; panelVisible = true
                            }
                            Spacer(Modifier.weight(1f))
                            TextButton(onClick = { panelVisible = !panelVisible }) {
                                Text(if (panelVisible) "Ocultar" else "Mostrar", fontSize = 10.sp, color = AccentBlue)
                            }
                        }
                        if (panelVisible) {
                            Divider(color = BorderColor)
                            Column(Modifier.fillMaxWidth().height(74.dp).padding(horizontal = 13.dp, vertical = 9.dp)) {
                                if (activePanel == "output") {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Icon(Icons.Rounded.Terminal, contentDescription = null, tint = AccentBlue, modifier = Modifier.size(14.dp))
                                        Text("  Consola de Zor Studio", color = SecondaryText, fontSize = 11.sp)
                                    }
                                    Text("El compilador y la ejecución de Zor aún no están integrados.", color = SecondaryText, fontSize = 10.sp)
                                } else if (diagnostics.isEmpty()) {
                                    Row(verticalAlignment = Alignment.CenterVertically) {
                                        Icon(Icons.Rounded.Check, contentDescription = null, tint = SuccessColor, modifier = Modifier.size(14.dp))
                                        Text("  Sin problemas detectados en la revisión básica.", color = SecondaryText, fontSize = 10.sp)
                                    }
                                } else {
                                    Column {
                                        diagnostics.take(3).forEach { issue ->
                                            Row(verticalAlignment = Alignment.CenterVertically) {
                                                Icon(Icons.Rounded.WarningAmber, contentDescription = null, tint = ErrorColor, modifier = Modifier.size(13.dp))
                                                Text("  $issue", color = SecondaryText, fontSize = 10.sp, maxLines = 1)
                                            }
                                        }
                                    }
                                }
                            }
                        }
                    }
                }

                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 16.dp, vertical = 4.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Text("ZOR", color = AccentBlue, fontWeight = FontWeight.Bold, fontSize = 9.sp, letterSpacing = 1.sp)
                    Text("  ·  Español latino  ·  UTF-8", color = SecondaryText, fontSize = 9.sp)
                    Spacer(Modifier.weight(1f))
                    TextButton(onClick = { showHelp = true }) {
                        Icon(Icons.Rounded.HelpOutline, contentDescription = null, modifier = Modifier.size(14.dp), tint = SecondaryText)
                        Text(" Ayuda", color = SecondaryText, fontSize = 10.sp)
                    }
                }
            }
        }

        if (showHelp) {
            AlertDialog(
                onDismissRequest = { showHelp = false },
                title = { Text("Zor Studio · Ayuda") },
                text = {
                    Text(
                        "Editor de código para el lenguaje Zor.\n\n" +
                            "• Nuevo, Abrir y Guardar administran documentos .zor.\n" +
                            "• Analizar comprueba tabuladores e indentación de cuatro espacios.\n" +
                            "• Buscar localiza texto dentro del documento.\n\n" +
                            "La revisión actual es básica: no reemplaza al compilador. La compilación y ejecución se habilitarán cuando el compilador real de Zor esté integrado. Android solo recibe acceso a los documentos que eliges en el selector del sistema."
                    )
                },
                confirmButton = { TextButton(onClick = { showHelp = false }) { Text("Entendido") } },
                containerColor = SurfaceTwo,
                titleContentColor = PrimaryText,
                textContentColor = SecondaryText
            )
        }

        if (showFind) {
            AlertDialog(
                onDismissRequest = { showFind = false },
                title = { Text("Buscar en el archivo") },
                text = {
                    Column {
                        OutlinedTextField(
                            value = findQuery,
                            onValueChange = { findQuery = it; findMessage = "" },
                            label = { Text("Texto que deseas encontrar") },
                            singleLine = true
                        )
                        if (findMessage.isNotEmpty()) {
                            Text(findMessage, color = SecondaryText, fontSize = 12.sp, modifier = Modifier.padding(top = 8.dp))
                        }
                    }
                },
                confirmButton = {
                    TextButton(onClick = {
                        if (findQuery.isBlank()) {
                            findMessage = "Escribe algo para buscar."
                        } else {
                            val start = (editor.selection.end).coerceAtMost(editor.text.length)
                            val found = editor.text.indexOf(findQuery, start, ignoreCase = true)
                                .takeIf { it >= 0 } ?: editor.text.indexOf(findQuery, ignoreCase = true)
                            if (found >= 0) {
                                editor = editor.copy(selection = TextRange(found, found + findQuery.length))
                                findMessage = "Coincidencia encontrada."
                            } else {
                                findMessage = "No se encontraron coincidencias."
                            }
                        }
                    }) { Text("Siguiente") }
                },
                dismissButton = { TextButton(onClick = { showFind = false }) { Text("Cerrar") } },
                containerColor = SurfaceTwo,
                titleContentColor = PrimaryText,
                textContentColor = SecondaryText
            )
        }

        if (showDiscardDialog) {
            AlertDialog(
                onDismissRequest = { showDiscardDialog = false },
                title = { Text("Hay cambios sin guardar") },
                text = { Text("¿Deseas descartar los cambios actuales? Esta acción no se puede deshacer.") },
                confirmButton = {
                    TextButton(onClick = {
                        showDiscardDialog = false
                        dirty = false
                        if (pendingAction == "new") {
                            editor = TextFieldValue("")
                            fileName = "programa.zor"
                            currentUriText = null
                            diagnostics = emptyList()
                            status = "Nuevo archivo · sin guardar"
                        } else {
                            openDocument.launch(arrayOf("*/*"))
                        }
                    }) { Text("Descartar") }
                },
                dismissButton = {
                    TextButton(onClick = { showDiscardDialog = false }) { Text("Cancelar") }
                },
                containerColor = SurfaceTwo,
                titleContentColor = PrimaryText,
                textContentColor = SecondaryText
            )
        }
    }
}

@Composable
private fun PanelTab(label: String, selected: Boolean, count: Int = 0, onClick: () -> Unit) {
    TextButton(onClick = onClick, contentPadding = androidx.compose.foundation.layout.PaddingValues(horizontal = 8.dp, vertical = 3.dp)) {
        Text(
            if (count > 0) "$label ($count)" else label,
            color = if (selected) AccentBlue else SecondaryText,
            fontWeight = if (selected) FontWeight.Bold else FontWeight.Medium,
            fontSize = 10.sp,
            letterSpacing = 0.5.sp
        )
    }
}

private fun displayName(uri: Uri): String? =
    uri.lastPathSegment?.substringAfterLast('/')?.substringAfterLast(':')?.takeIf { it.isNotBlank() }

private fun checkIndentation(source: String): List<String> {
    val issues = mutableListOf<String>()
    source.lines().forEachIndexed { index, line ->
        val leading = line.takeWhile { it == ' ' || it == '\t' }
        when {
            '\t' in leading -> issues += "Línea ${index + 1}: usa espacios, no tabuladores."
            leading.length % 4 != 0 -> issues += "Línea ${index + 1}: la indentación debe avanzar en bloques de 4 espacios."
        }
    }
    return issues
}
