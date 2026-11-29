package dev.vambella.zorstudio.git

import org.eclipse.jgit.api.Git
import org.eclipse.jgit.diff.DiffFormatter
import org.eclipse.jgit.lib.PersonIdent
import org.eclipse.jgit.storage.file.FileRepositoryBuilder
import java.io.ByteArrayOutputStream
import java.io.File

data class GitChangeInfo(val path: String, val status: String)
data class GitCommitInfo(val id: String, val shortMessage: String, val author: String, val timestamp: Long)
data class GitSnapshot(
    val initialized: Boolean,
    val branch: String,
    val changes: List<GitChangeInfo>,
    val commits: List<GitCommitInfo>,
    val branches: List<String>
)

class GitRepositoryManager(private val directory: File) {
    private fun open(): Git {
        val repository = FileRepositoryBuilder()
            .setGitDir(File(directory, ".git"))
            .readEnvironment()
            .findGitDir()
            .build()
        check(repository.objectDatabase.exists()) { "El repositorio Git no está inicializado." }
        return Git(repository)
    }

    fun initialize(): GitSnapshot {
        directory.mkdirs()
        if (!File(directory, ".git").exists()) Git.init().setDirectory(directory).call().use { }
        return snapshot()
    }

    fun cloneRepository(rawUrl: String): GitSnapshot {
        val url = rawUrl.trim()
        require(url.startsWith("https://", ignoreCase = true)) {
            "Por ahora solo se admiten URLs HTTPS. No se guardan credenciales en texto plano."
        }
        require(url.length <= 2048 && !url.contains('\n') && !url.contains('\r')) { "URL no válida." }
        val parent = directory.parentFile ?: error("No se pudo resolver el directorio del proyecto.")
        parent.mkdirs()
        val staging = File(parent, directory.name + "-clone-staging")
        val backup = File(parent, directory.name + "-previous")
        staging.deleteRecursively()
        backup.deleteRecursively()
        Git.cloneRepository().setURI(url).setDirectory(staging).call().use { }
        if (directory.exists() && !directory.renameTo(backup)) {
            staging.deleteRecursively()
            error("No se pudo respaldar el proyecto actual; no se reemplazó.")
        }
        if (!staging.renameTo(directory)) {
            if (backup.exists()) backup.renameTo(directory)
            staging.deleteRecursively()
            error("No se pudo activar el repositorio clonado; se restauró el proyecto anterior.")
        }
        backup.deleteRecursively()
        return snapshot()
    }

    fun configureRemote(rawUrl: String): GitSnapshot {
        val url = rawUrl.trim()
        require(url.startsWith("https://", ignoreCase = true)) { "El remoto debe usar HTTPS." }
        require(url.length <= 2048 && !url.contains('\n') && !url.contains('\r')) { "URL no válida." }
        open().use { git ->
            val config = git.repository.config
            config.setString("remote", "origin", "url", url)
            config.setString("remote", "origin", "fetch", "+refs/heads/*:refs/remotes/origin/*")
            config.save()
        }
        return snapshot()
    }

    fun fetch(): GitSnapshot {
        open().use { git ->
            check(git.repository.config.getString("remote", "origin", "url") != null) {
                "No hay un remoto origin configurado."
            }
            git.fetch().setRemote("origin").call()
        }
        return snapshot()
    }

    fun stageAll(): GitSnapshot {
        open().use { git ->
            git.add().addFilepattern(".").call()
            val status = git.status().call()
            (status.removed + status.missing).forEach { path ->
                git.rm().addFilepattern(path).call()
            }
        }
        return snapshot()
    }

    fun stage(path: String): GitSnapshot {
        requireSafePath(path)
        open().use { git ->
            val status = git.status().call()
            if (path in status.removed || path in status.missing) {
                git.rm().addFilepattern(path).call()
            } else {
                git.add().addFilepattern(path).call()
            }
        }
        return snapshot()
    }

    fun unstage(path: String): GitSnapshot {
        requireSafePath(path)
        open().use { git -> git.reset().addPath(path).call() }
        return snapshot()
    }

    fun commit(message: String): GitSnapshot {
        require(message.isNotBlank()) { "Escribe un mensaje para el commit." }
        require(message.length <= 500) { "El mensaje del commit supera 500 caracteres." }
        open().use { git ->
            val status = git.status().call()
            check(status.added.isNotEmpty() || status.changed.isNotEmpty() || status.removed.isNotEmpty()) {
                "No hay cambios preparados para confirmar. Usa Preparar cambios primero."
            }
            val identity = PersonIdent("Zor Studio", "zor-studio@localhost")
            git.commit().setMessage(message.trim()).setAuthor(identity).setCommitter(identity).call()
        }
        return snapshot()
    }

    fun checkout(branch: String): GitSnapshot {
        require(branch.isNotBlank() && branch.length <= 200) { "Nombre de rama no válido." }
        open().use { git ->
            check(git.status().call().isClean) { "Guarda o prepara tus cambios antes de cambiar de rama." }
            git.checkout().setName(branch).call()
        }
        return snapshot()
    }

    fun diff(staged: Boolean = false): String {
        open().use { git ->
            val output = ByteArrayOutputStream()
            DiffFormatter(output).use { formatter ->
                formatter.setRepository(git.repository)
                formatter.format(git.diff().setCached(staged).call())
            }
            val label = if (staged) "preparadas" else "sin preparar"
            return output.toString(Charsets.UTF_8.name()).ifBlank { "No hay diferencias $label." }
        }
    }

    fun snapshot(): GitSnapshot {
        if (!File(directory, ".git").exists()) {
            return GitSnapshot(false, "", emptyList(), emptyList(), emptyList())
        }
        open().use { git ->
            val status = git.status().call()
            val changes = buildList {
                status.added.forEach { add(GitChangeInfo(it, "Añadido · preparado")) }
                status.changed.forEach { add(GitChangeInfo(it, "Modificado · preparado")) }
                status.removed.forEach { add(GitChangeInfo(it, "Eliminado · preparado")) }
                status.modified.forEach { add(GitChangeInfo(it, "Modificado")) }
                status.untracked.forEach { add(GitChangeInfo(it, "Sin seguimiento")) }
                status.missing.forEach { add(GitChangeInfo(it, "Eliminado localmente")) }
                status.conflicting.forEach { add(GitChangeInfo(it, "Conflicto")) }
            }.distinctBy { it.path to it.status }
            val commits = runCatching {
                git.log().setMaxCount(50).call().map { commit ->
                    GitCommitInfo(commit.name, commit.shortMessage, commit.authorIdent?.name ?: "Desconocido", commit.commitTime.toLong() * 1000L)
                }
            }.getOrDefault(emptyList())
            val branches = git.branchList().call().map { it.name.removePrefix("refs/heads/") }.sorted()
            return GitSnapshot(true, git.repository.branch ?: "", changes, commits, branches)
        }
    }

    private fun requireSafePath(path: String) {
        require(path.isNotBlank() && !path.startsWith("/") && !path.split('/').any { it == ".." }) {
            "Ruta de archivo no válida."
        }
    }
}
