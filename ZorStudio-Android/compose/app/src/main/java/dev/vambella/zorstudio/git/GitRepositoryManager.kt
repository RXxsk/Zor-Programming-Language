package dev.vambella.zorstudio.git

import org.eclipse.jgit.api.Git
import org.eclipse.jgit.diff.DiffFormatter
import org.eclipse.jgit.lib.PersonIdent
import org.eclipse.jgit.lib.RefSpec
import org.eclipse.jgit.transport.CredentialsProvider
import org.eclipse.jgit.transport.UsernamePasswordCredentialsProvider
import org.eclipse.jgit.api.MergeCommand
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
    val branches: List<String>,
    val remoteBranches: List<String> = emptyList()
)

class GitRepositoryManager(private val directory: File) {
    private fun validateHttpsUrl(rawUrl: String): String {
        val url = rawUrl.trim()
        require(url.length <= 2048 && !url.contains('\n') && !url.contains('\r')) { "URL no válida." }
        val uri = runCatching { java.net.URI(url) }
            .getOrElse { throw IllegalArgumentException("URL no válida.", it) }
        require(
            uri.scheme.equals("https", ignoreCase = true) &&
                !uri.host.isNullOrBlank() &&
                uri.rawUserInfo == null &&
                uri.rawQuery == null &&
                uri.rawFragment == null
        ) {
            "Usa una URL HTTPS sin credenciales ni parámetros. Introduce las credenciales en los campos seguros."
        }
        return url
    }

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

    fun cloneRepository(rawUrl: String, credentials: GitCredentials? = null): GitSnapshot {
        val url = validateHttpsUrl(rawUrl)
        val parent = directory.parentFile ?: error("No se pudo resolver el directorio del proyecto.")
        parent.mkdirs()
        val staging = File(parent, directory.name + "-clone-staging")
        var backup = File(parent, "${directory.name}-previous-${System.currentTimeMillis()}")
        var suffix = 1
        while (backup.exists()) {
            backup = File(parent, "${directory.name}-previous-${System.currentTimeMillis()}-${suffix++}")
        }
        staging.deleteRecursively()
        val clone = Git.cloneRepository().setURI(url).setDirectory(staging)
        credentials?.let { clone.setCredentialsProvider(credentialsProvider(it)) }
        try {
            clone.call().use { }
        } catch (error: Exception) {
            staging.deleteRecursively()
            throw error
        }

        // Keep the previous project as a recoverable backup; never delete user data here.
        activateClone(staging, backup)
        return snapshot()
    }

    internal fun activateClone(staging: File, backup: File) {
        check(staging.isDirectory) { "El repositorio clonado no está disponible." }
        check(!backup.exists()) { "La copia de seguridad ya existe." }
        if (directory.exists() && !directory.renameTo(backup)) {
            staging.deleteRecursively()
            error("No se pudo respaldar el proyecto actual; no se reemplazó.")
        }
        if (!staging.renameTo(directory)) {
            val restored = !backup.exists() || backup.renameTo(directory)
            staging.deleteRecursively()
            if (restored) {
                error("No se pudo activar el repositorio clonado; se restauró el proyecto anterior.")
            }
            error("No se pudo activar el repositorio; el proyecto anterior permanece respaldado en ${backup.absolutePath}.")
        }
    }

    fun configureRemote(rawUrl: String): GitSnapshot {
        val url = validateHttpsUrl(rawUrl)
        open().use { git ->
            val config = git.repository.config
            config.setString("remote", "origin", "url", url)
            config.setString("remote", "origin", "fetch", "+refs/heads/*:refs/remotes/origin/*")
            config.save()
        }
        return snapshot()
    }

    fun fetch(credentials: GitCredentials? = null): GitSnapshot {
        open().use { git ->
            check(git.repository.config.getString("remote", "origin", "url") != null) {
                "No hay un remoto origin configurado."
            }
            val fetch = git.fetch().setRemote("origin")
            credentials?.let { fetch.setCredentialsProvider(credentialsProvider(it)) }
            fetch.call()
        }
        return snapshot()
    }

    fun pull(credentials: GitCredentials? = null): GitSnapshot {
        open().use { git ->
            val branch = git.repository.branch ?: error("No hay una rama local activa.")
            check(git.status().call().isClean) {
                "No se puede hacer Pull con cambios locales. Prepara y confirma o guarda tus cambios."
            }
            val branchConfig = git.repository.config.getConfig("branch", branch)
            val remote = branchConfig.getString("remote") ?: "origin"
            val mergeRef = branchConfig.getString("merge") ?: "refs/heads/$branch"
            require(mergeRef.startsWith("refs/heads/") && mergeRef.removePrefix("refs/heads/").isNotBlank()) {
                "La rama no tiene una referencia remota válida configurada."
            }
            check(remote != ".") { "Pull desde una rama local no está disponible en esta versión." }
            val remoteBranch = mergeRef.removePrefix("refs/heads/")
            check(git.repository.config.getString("remote", remote, "url") != null) {
                "No está configurado el remoto '$remote'."
            }
            check(git.repository.findRef("refs/remotes/$remote/$remoteBranch") != null) {
                "No existe $remote/$remoteBranch. Ejecuta Fetch y revisa las ramas remotas."
            }
            val pull = git.pull()
                .setRemote(remote)
                .setRemoteBranchName(remoteBranch)
                .setFastForward(MergeCommand.FastForwardMode.FF_ONLY)
            credentials?.let { pull.setCredentialsProvider(credentialsProvider(it)) }
            val result = pull.call()
            check(result.isSuccessful) {
                "Pull no aplicado: la rama divergió o requiere integración manual. Tus cambios locales se conservaron."
            }
        }
        return snapshot()
    }

    fun push(credentials: GitCredentials? = null): GitSnapshot {
        open().use { git ->
            val branch = git.repository.branch ?: error("No hay una rama local activa.")
            check(git.status().call().isClean) {
                "Hay cambios sin confirmar. Crea un commit antes de Push."
            }
            check(git.repository.config.getString("remote", "origin", "url") != null) {
                "No hay un remoto origin configurado."
            }
            val push = git.push()
                .setRemote("origin")
                .setRefSpecs(RefSpec("refs/heads/$branch:refs/heads/$branch"))
            credentials?.let { push.setCredentialsProvider(credentialsProvider(it)) }
            val results = push.call().toList()
            val rejected = results.flatMap { it.remoteUpdates }.filter { update ->
                update.status != org.eclipse.jgit.transport.RemoteRefUpdate.Status.OK &&
                    update.status != org.eclipse.jgit.transport.RemoteRefUpdate.Status.UP_TO_DATE
            }
            check(rejected.isEmpty()) {
                "Push rechazado por el remoto. Puede haber commits nuevos; ejecuta Fetch/Pull y revisa el historial."
            }
            // A successful push publishes the current branch and records its upstream,
            // so subsequent Pull operations target the same remote branch.
            val config = git.repository.config
            config.setString("branch", branch, "remote", "origin")
            config.setString("branch", branch, "merge", "refs/heads/$branch")
            config.save()
        }
        return snapshot()
    }

    fun createBranch(name: String): GitSnapshot {
        requireValidBranchName(name)
        open().use { git ->
            check(git.status().call().isClean) { "Confirma o guarda tus cambios antes de crear una rama." }
            check(git.repository.findRef("refs/heads/$name") == null) { "La rama ya existe." }
            git.branchCreate().setName(name).call()
            git.checkout().setName(name).call()
        }
        return snapshot()
    }

    fun createTrackingBranch(remoteBranch: String): GitSnapshot {
        val name = remoteBranch.removePrefix("origin/")
        requireValidBranchName(name)
        open().use { git ->
            check(git.status().call().isClean) { "Confirma o guarda tus cambios antes de cambiar de rama." }
            check(git.repository.findRef("refs/remotes/origin/$name") != null) { "La rama remota no existe. Ejecuta Fetch." }
            check(git.repository.findRef("refs/heads/$name") == null) { "Ya existe una rama local con ese nombre." }
            git.branchCreate()
                .setName(name)
                .setStartPoint("origin/$name")
                .setUpstreamMode(org.eclipse.jgit.api.CreateBranchCommand.SetupUpstreamMode.SET_UPSTREAM)
                .call()
            git.checkout().setName(name).call()
        }
        return snapshot()
    }

    fun deleteBranch(name: String): GitSnapshot {
        requireValidBranchName(name)
        open().use { git ->
            check(name != git.repository.branch) { "No puedes eliminar la rama que está activa." }
            git.branchDelete().setBranchNames(name).setForce(false).call()
        }
        return snapshot()
    }

    private fun requireValidBranchName(name: String) {
        require(name.isNotBlank() && name.length <= 200 &&
            org.eclipse.jgit.lib.Repository.isValidRefName("refs/heads/$name")) {
            "Nombre de rama no válido."
        }
    }

    private fun credentialsProvider(credentials: GitCredentials): CredentialsProvider {
        return UsernamePasswordCredentialsProvider(credentials.username, credentials.token)
    }

    fun stageAll(): GitSnapshot {
        open().use { git ->
            git.add().addFilepattern(".").call()
            // AddCommand may already stage deletions. Only remove paths still missing
            // from the index; re-running git rm for an already-staged deletion can fail.
            val status = git.status().call()
            status.missing.forEach { missingPath ->
                git.rm().addFilepattern(missingPath).call()
            }
        }
        return snapshot()
    }

    fun stage(path: String): GitSnapshot {
        requireSafePath(path)
        open().use { git ->
            val status = git.status().call()
            when {
                path in status.removed -> Unit // Already staged as deleted.
                path in status.missing -> git.rm().addFilepattern(path).call()
                else -> git.add().addFilepattern(path).call()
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
            val remoteBranches = git.branchList()
                .setListMode(org.eclipse.jgit.api.ListBranchCommand.ListMode.REMOTE)
                .call().map { it.name.removePrefix("refs/remotes/origin/") }
                .filterNot { it == "HEAD" }.distinct().sorted()
            return GitSnapshot(true, git.repository.branch ?: "", changes, commits, branches, remoteBranches)
        }
    }

    private fun requireSafePath(path: String) {
        require(
            path.isNotBlank() &&
                !path.startsWith("/") &&
                !path.contains('\\') &&
                path.split('/').none { it.isBlank() || it == "." || it == ".." } &&
                path != ".git" &&
                !path.startsWith(".git/")
        ) {
            "Ruta de archivo no válida."
        }
    }
}
