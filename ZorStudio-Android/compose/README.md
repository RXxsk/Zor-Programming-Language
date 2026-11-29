# Zor Studio para Android

La interfaz Android utiliza **Jetpack Compose y Material 3**. El proyecto Gradle está en \`compose/\` y genera una aplicación Android estándar.

## Funciones disponibles

- Editor de texto Zor adaptable a pantallas pequeñas.
- Crear documentos, abrirlos y guardarlos mediante Storage Access Framework.
- Análisis integrado del subconjunto documentado **Zor v0.1** desde el botón **Analizar**.
- Diagnósticos léxicos, de indentación, sintácticos, semánticos y de propiedad con línea y columna.
- Inferencia básica de tipos entero, decimal y texto.
- Detección de nombres duplicados, identificadores no declarados y usos anteriores a la declaración.
- Comprobación limitada de movimientos: enteros y decimales son Copy; el texto se mueve al inicializar otra variable desde un identificador.
- Pruebas unitarias para el analizador Android.

## Alcance del analizador integrado

El analizador acepta únicamente:

- \`definir nombre = valor\`
- \`mostrar valor\`
- Literales enteros, decimales, cadenas de una línea e identificadores.
- Una instrucción por línea y líneas vacías.

No implementa todavía expresiones, bloques, condiciones, funciones, comentarios, préstamos explícitos, lifetimes, runtime ni generación de código nativo. La regla Copy/Move es limitada al subconjunto v0.1 y no representa una garantía de seguridad para el lenguaje completo.

El botón **Ejecutar · Preview** continúa usando el simulador experimental existente; no invoca el compilador ni debe confundirse con ejecución nativa.

## Compilación y pruebas

Requisitos: JDK 17, Android SDK 35 y Gradle 8.9 o compatible con Android Gradle Plugin 8.7.3.

\`\`\`bash
cd compose
gradle :app:testDebugUnitTest
gradle :app:lintDebug
gradle :app:assembleDebug
\`\`\`

APK: \`app/build/outputs/apk/debug/app-debug.apk\`.

## Permisos y privacidad

La aplicación usa Storage Access Framework. El usuario elige cada archivo; la aplicación no solicita permisos generales de almacenamiento ni acceso amplio a todos los archivos.
