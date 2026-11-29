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

## Control de versiones Git

La sección **Git** utiliza JGit sobre el directorio privado del proyecto Android:

- Inicializar un repositorio local y clonar repositorios por HTTPS.
- Configurar el remoto `origin`, ejecutar `Fetch` y consultar ramas remotas.
- Preparar y retirar archivos del staging, consultar diferencias y crear commits.
- Consultar historial reciente, cambiar entre ramas locales y crear ramas nuevas.
- Crear ramas locales vinculadas a ramas remotas y eliminar ramas locales no activas que Git permita eliminar.
- Ejecutar `Pull` únicamente mediante avance rápido (`FF_ONLY`) para evitar integrar divergencias de forma automática.
- Ejecutar `Push` sin forzar actualizaciones; los rechazos del remoto se informan y requieren revisión.

Para repositorios que requieren autenticación se admite usuario y token personal HTTPS. Si se decide guardarlo, se cifra con una clave AES protegida por Android Keystore; el token no se escribe en la URL ni en el archivo de configuración Git. Para GitHub, el token debe tener permiso de contenido de lectura y escritura. Las credenciales no se comparten ni se sincronizan.

La clonación reemplaza el proyecto local actual y por eso exige confirmación en la interfaz. Si existe una copia de seguridad de una clonación anterior, la operación se detiene para evitar sobrescribirla.

### Límites actuales de Git

- Solo transporte HTTPS; SSH no está implementado.
- `Pull` no realiza merge ni rebase automático: si las ramas divergieron, se detiene sin sobrescribir cambios.
- La resolución de conflictos es manual: editar el archivo en el Editor, preparar el archivo resuelto y luego crear el commit.
- No se incluyen todavía tags, cherry-pick, rebase interactivo, submódulos ni gestión avanzada de remotos.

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
