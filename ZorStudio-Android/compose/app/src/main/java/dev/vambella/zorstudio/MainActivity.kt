package dev.vambella.zorstudio

import android.net.Uri
import android.os.Bundle
import androidx.activity.ComponentActivity
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.compose.setContent
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.background
import androidx.compose.foundation.layout.Arrangement
import androidx.compose.foundation.layout.Box
import androidx.compose.foundation.layout.Column
import androidx.compose.foundation.layout.Row
import androidx.compose.foundation.layout.Spacer
import androidx.compose.foundation.layout.WindowInsets
import androidx.compose.foundation.layout.fillMaxSize
import androidx.compose.foundation.layout.fillMaxWidth
import androidx.compose.foundation.layout.imePadding
import androidx.compose.foundation.layout.navigationBars
import androidx.compose.foundation.layout.padding
import androidx.compose.foundation.layout.size
import androidx.compose.foundation.layout.statusBars
import androidx.compose.foundation.layout.windowInsetsPadding
import androidx.compose.foundation.rememberScrollState
import androidx.compose.foundation.horizontalScroll
import androidx.compose.foundation.shape.RoundedCornerShape
import androidx.compose.foundation.text.BasicTextField
import androidx.compose.foundation.text.KeyboardOptions
import androidx.compose.material.icons.Icons
import androidx.compose.material.icons.rounded.Code
import androidx.compose.material.icons.rounded.FolderOpen
import androidx.compose.material.icons.rounded.HelpOutline
import androidx.compose.material.icons.rounded.PlayArrow
import androidx.compose.material.icons.rounded.Refresh
import androidx.compose.material.icons.rounded.Save
import androidx.compose.material.icons.rounded.Search
import androidx.compose.material.icons.rounded.Terminal
import androidx.compose.material.icons.rounded.CreateNewFolder
import androidx.compose.material3.AlertDialog
import androidx.compose.material3.Button
import androidx.compose.material3.ButtonDefaults
import androidx.compose.material3.Divider
import androidx.compose.material3.FilledTonalButton
import androidx.compose.material3.Icon
import androidx.compose.material3.MaterialTheme
import androidx.compose.material3.OutlinedButton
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
import androidx.compose.ui.text.TextStyle
import androidx.compose.ui.text.font.FontFamily
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.text.input.KeyboardCapitalization
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.sp
import androidx.compose.ui.platform.LocalContext
import java.io.IOException

private val Canvas = Color(0xFF101319)
private val Panel = Color(0xFF191F29)
private val PanelRaised = Color(0xFF222B38)
private val Accent = Color(0xFF8AB4F8)
private val TextMain = Color(0xFFE5EAF2)
private val TextMuted = Color(0xFF9AA8BA)
private const val Starter = "# Mi primer programa en Zor\n\ndefinir mensaje = \"Hola desde Zor Studio\"\nmostrar mensaje\n"

class MainActivity : ComponentActivity() {
    override fun onCreate(savedInstanceState: Bundle?) {
        super.onCreate(savedInstanceState)
        setContent { ZorStudioApp() }
    }
}

@Composable
private fun ZorStudioApp() {
    val context = LocalContext.current
    var source by rememberSaveable { mutableStateOf(Starter) }
    var fileName by rememberSaveable { mutableStateOf("programa.zor") }
    var status by rememberSaveable { mutableStateOf("Listo · Espacios de indentación: 4") }
    var currentUri by remember { mutableStateOf<Uri?>(null) }
    var showHelp by remember { mutableStateOf(false) }

    val openDocument = rememberLauncherForActivityResult(ActivityResultContracts.OpenDocument()) { uri ->
        if (uri != null) {
            try {
                val readFlag = android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION
                val writeFlag = android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                val canPersistWrite = try {
                    context.contentResolver.takePersistableUriPermission(uri, readFlag or writeFlag)
                    true
                } catch (_: SecurityException) {
                    try {
                        context.contentResolver.takePersistableUriPermission(uri, readFlag)
                    } catch (_: SecurityException) {
                        // El acceso temporal sigue siendo válido durante esta sesión.
                    }
                    false
                }
                val text = context.contentResolver.openInputStream(uri)?.bufferedReader()?.use { it.readText() }
                    ?: throw IOException("No se pudo leer el documento")
                source = text
                currentUri = if (canPersistWrite) uri else null
                fileName = uri.lastPathSegment?.substringAfterLast('/')?.ifBlank { "programa.zor" } ?: "programa.zor"
                status = if (canPersistWrite) "Archivo abierto correctamente" else "Archivo abierto · usa Guardar como para conservar cambios"
            } catch (error: Exception) {
                status = "No se pudo abrir: ${error.localizedMessage ?: "error de lectura"}"
            }
        }
    }

    val createDocument = rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("text/plain")) { uri ->
        if (uri != null) {
            try {
                context.contentResolver.openOutputStream(uri, "wt")?.bufferedWriter()?.use { it.write(source) }
                    ?: throw IOException("No se pudo escribir el documento")
                val canPersistWrite = try {
                    context.contentResolver.takePersistableUriPermission(
                        uri,
                        android.content.Intent.FLAG_GRANT_READ_URI_PERMISSION or
                            android.content.Intent.FLAG_GRANT_WRITE_URI_PERMISSION
                    )
                    true
                } catch (_: SecurityException) {
                    false
                }
                currentUri = if (canPersistWrite) uri else null
                fileName = uri.lastPathSegment?.substringAfterLast('/')?.ifBlank { "programa.zor" } ?: "programa.zor"
                status = if (canPersistWrite) "Archivo guardado correctamente" else "Archivo guardado · vuelve a elegirlo para editarlo después"
            } catch (error: Exception) {
                status = "No se pudo guardar: ${error.localizedMessage ?: "error de escritura"}"
            }
        }
    }

    fun saveCurrent() {
        val uri = currentUri
        if (uri == null) {
            createDocument.launch(if (fileName.endsWith(".zor")) fileName else "$fileName.zor")
        } else {
            try {
                context.contentResolver.openOutputStream(uri, "wt")?.bufferedWriter()?.use { it.write(source) }
                    ?: throw IOException("No se pudo escribir el documento")
                status = "Cambios guardados"
            } catch (error: Exception) {
                status = "No se pudo guardar: ${error.localizedMessage ?: "error de escritura"}"
            }
        }
    }

    MaterialTheme(
        colorScheme = darkColorScheme(
            primary = Accent,
            onPrimary = Color(0xFF10213A),
            background = Canvas,
            surface = Panel,
            surfaceVariant = PanelRaised,
            onBackground = TextMain,
            onSurface = TextMain,
            onSurfaceVariant = TextMuted
        )
    ) {
        Scaffold(
            containerColor = Canvas,
            contentWindowInsets = WindowInsets(0, 0, 0, 0),
            bottomBar = {
                Surface(color = Panel, tonalElevation = 2.dp) {
                    Row(
                        modifier = Modifier.fillMaxWidth().windowInsetsPadding(WindowInsets.navigationBars)
                            .padding(horizontal = 16.dp, vertical = 10.dp),
                        verticalAlignment = Alignment.CenterVertically,
                        horizontalArrangement = Arrangement.SpaceBetween
                    ) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Box(Modifier.size(8.dp).background(Color(0xFF69C58B), RoundedCornerShape(50)))
                            Text(status, modifier = Modifier.padding(start = 9.dp), color = TextMuted, fontSize = 12.sp, maxLines = 2)
                        }
                        Text("${source.lines().count()} líneas · ${source.length} caracteres", color = TextMuted, fontSize = 11.sp)
                    }
                }
            }
        ) { padding ->
            Column(
                modifier = Modifier.fillMaxSize().padding(padding)
                    .windowInsetsPadding(WindowInsets.statusBars)
                    .imePadding()
            ) {
                Row(
                    modifier = Modifier.fillMaxWidth().padding(horizontal = 18.dp, vertical = 14.dp),
                    verticalAlignment = Alignment.CenterVertically
                ) {
                    Surface(color = Accent.copy(alpha = 0.16f), shape = RoundedCornerShape(13.dp)) {
                        Icon(Icons.Rounded.Code, contentDescription = null, tint = Accent, modifier = Modifier.padding(10.dp).size(25.dp))
                    }
                    Column(Modifier.padding(start = 12.dp).weight(1f)) {
                        Text("Zor Studio", fontSize = 21.sp, fontWeight = FontWeight.Bold, color = TextMain)
                        Text("ENTORNO DE DESARROLLO", fontSize = 10.sp, letterSpacing = 1.4.sp, color = TextMuted)
                    }
                    Icon(Icons.Rounded.Terminal, contentDescription = "Zor", tint = Accent)
                }

                Row(
                    modifier = Modifier.fillMaxWidth().horizontalScroll(rememberScrollState())
                        .padding(horizontal = 12.dp, vertical = 4.dp),
                    horizontalArrangement = Arrangement.spacedBy(8.dp)
                ) {
                    FilledTonalButton(onClick = {
                        source = ""
                        fileName = "programa.zor"
                        currentUri = null
                        status = "Documento nuevo"
                    }) {
                        Icon(Icons.Rounded.CreateNewFolder, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text(" Nuevo")
                    }
                    OutlinedButton(onClick = { openDocument.launch(arrayOf("*/*")) }) {
                        Icon(Icons.Rounded.FolderOpen, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text(" Abrir")
                    }
                    Button(onClick = { saveCurrent() }) {
                        Icon(Icons.Rounded.Save, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text(" Guardar")
                    }
                    OutlinedButton(onClick = {
                        val issues = checkIndentation(source)
                        status = if (issues.isEmpty()) "Revisión básica correcta · indentación de 4 espacios"
                        else issues.first()
                    }) {
                        Icon(Icons.Rounded.Search, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text(" Revisar")
                    }
                    OutlinedButton(onClick = { showHelp = true }) {
                        Icon(Icons.Rounded.HelpOutline, contentDescription = null, modifier = Modifier.size(17.dp))
                        Text(" Ayuda")
                    }
                }

                Surface(
                    modifier = Modifier.fillMaxSize().padding(horizontal = 12.dp, vertical = 10.dp),
                    color = Panel,
                    shape = RoundedCornerShape(18.dp),
                    tonalElevation = 1.dp
                ) {
                    Column(Modifier.fillMaxSize().padding(14.dp)) {
                        Row(verticalAlignment = Alignment.CenterVertically) {
                            Text(fileName, color = TextMain, fontWeight = FontWeight.SemiBold, modifier = Modifier.weight(1f))
                            Surface(color = Accent.copy(alpha = 0.14f), shape = RoundedCornerShape(7.dp)) {
                                Text("ZOR", color = Accent, fontSize = 10.sp, fontWeight = FontWeight.Bold, modifier = Modifier.padding(horizontal = 9.dp, vertical = 5.dp))
                            }
                        }
                        Divider(color = Color(0xFF303A49), modifier = Modifier.padding(top = 12.dp, bottom = 10.dp))
                        BasicTextField(
                            value = source,
                            onValueChange = { source = it; status = "Modificado · sin guardar" },
                            modifier = Modifier.fillMaxSize().background(Color(0xFF121720), RoundedCornerShape(12.dp)).padding(14.dp),
                            textStyle = TextStyle(color = TextMain, fontFamily = FontFamily.Monospace, fontSize = 15.sp, lineHeight = 23.sp),
                            keyboardOptions = KeyboardOptions(capitalization = KeyboardCapitalization.Sentences),
                            cursorBrush = androidx.compose.ui.graphics.SolidColor(Accent),
                            decorationBox = { inner ->
                                Box {
                                    if (source.isEmpty()) Text("Escribe tu programa Zor aquí…", color = TextMuted, fontFamily = FontFamily.Monospace)
                                    inner()
                                }
                            }
                        )
                    }
                }
            }
        }

        if (showHelp) {
            AlertDialog(
                onDismissRequest = { showHelp = false },
                title = { Text("Ayuda de Zor Studio") },
                text = {
                    Text("Crea y edita archivos .zor. Usa cuatro espacios para cada nivel de indentación. Abrir y Guardar utilizan el selector seguro de documentos de Android; Zor Studio solo accede a los archivos que eliges. La compilación y ejecución se habilitarán al integrar el compilador real de Zor.")
                },
                confirmButton = { TextButton(onClick = { showHelp = false }) { Text("Entendido") } },
                containerColor = PanelRaised,
                titleContentColor = TextMain,
                textContentColor = TextMuted
            )
        }
    }
}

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
