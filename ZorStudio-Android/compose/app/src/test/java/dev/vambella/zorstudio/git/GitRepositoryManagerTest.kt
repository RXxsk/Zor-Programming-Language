package dev.vambella.zorstudio.git

import org.junit.Assert.assertEquals
import org.junit.Assert.assertFalse
import org.junit.Assert.assertTrue
import org.junit.Rule
import org.junit.Test
import org.junit.rules.TemporaryFolder

class GitRepositoryManagerTest {
    @get:Rule
    val temporaryFolder = TemporaryFolder()

    @Test
    fun pushConfiguresUpstreamAndPullUsesTheTrackedRemoteBranch() {
        val remote = temporaryFolder.newFolder("upstream-remote.git")
        org.eclipse.jgit.api.Git.init().setBare(true).setDirectory(remote).call().use { }

        val project = temporaryFolder.newFolder("upstream-project")
        val manager = GitRepositoryManager(project)
        val initialized = manager.initialize()
        val branch = initialized.branch

        org.eclipse.jgit.api.Git.open(project).use { git ->
            git.repository.config.setString("remote", "origin", "url", remote.absolutePath)
            git.repository.config.setString("remote", "origin", "fetch", "+refs/heads/*:refs/remotes/origin/*")
            git.repository.config.save()
        }

        project.resolve("principal.zor").writeText("mostrar \"base\"\n")
        manager.stageAll()
        manager.commit("commit inicial")
        manager.push()

        org.eclipse.jgit.api.Git.open(project).use { git ->
            assertEquals("origin", git.repository.config.getString("branch", branch, "remote"))
            assertEquals("refs/heads/$branch", git.repository.config.getString("branch", branch, "merge"))
        }

        val collaborator = temporaryFolder.newFolder("upstream-collaborator")
        org.eclipse.jgit.api.Git.cloneRepository()
            .setURI(remote.absolutePath)
            .setDirectory(collaborator)
            .call().use { git ->
                collaborator.resolve("remoto.txt").writeText("cambio remoto\n")
                git.add().addFilepattern("remoto.txt").call()
                val identity = org.eclipse.jgit.lib.PersonIdent("Colaborador", "colaborador@localhost")
                git.commit().setMessage("commit remoto").setAuthor(identity).setCommitter(identity).call()
                git.push().call()
            }

        val pulled = manager.pull()

        assertTrue(pulled.changes.isEmpty())
        assertEquals("cambio remoto\n", project.resolve("remoto.txt").readText())
    }

    @Test
    fun initializeStageAndCommitCreatesRealHistory() {
        val project = temporaryFolder.newFolder("project")
        val manager = GitRepositoryManager(project)

        val initial = manager.initialize()
        assertTrue(initial.initialized)
        assertTrue(initial.branch.isNotBlank())

        project.resolve("principal.zor").writeText("mostrar \"Hola\"\n")
        val staged = manager.stageAll()
        assertEquals(1, staged.changes.size)
        assertTrue(staged.changes.single().status.contains("preparado"))

        val committed = manager.commit("primer commit")
        assertTrue(committed.changes.isEmpty())
        assertEquals(1, committed.commits.size)
        assertEquals("primer commit", committed.commits.first().shortMessage)
    }

    @Test
    fun unstageReturnsNewFileToUntrackedState() {
        val project = temporaryFolder.newFolder("unstage")
        val manager = GitRepositoryManager(project)
        manager.initialize()
        project.resolve("nuevo.zor").writeText("mostrar 1\n")

        manager.stage("nuevo.zor")
        val result = manager.unstage("nuevo.zor")

        assertTrue(result.changes.any { it.path == "nuevo.zor" && it.status == "Sin seguimiento" })
    }


    @Test
    fun createBranchSwitchesToNewBranchAndDeleteProtectsCurrentBranch() {
        val project = temporaryFolder.newFolder("branches")
        val manager = GitRepositoryManager(project)
        val initial = manager.initialize()
        val defaultBranch = initial.branch
        project.resolve("principal.zor").writeText("mostrar 1\n")
        manager.stageAll()
        manager.commit("base")

        val created = manager.createBranch("feature/prueba")
        assertEquals("feature/prueba", created.branch)
        assertTrue("feature/prueba" in created.branches)

        val activeDelete = runCatching { manager.deleteBranch("feature/prueba") }.exceptionOrNull()
        assertTrue(activeDelete is IllegalStateException)

        manager.checkout(defaultBranch)
        val deleted = manager.deleteBranch("feature/prueba")
        assertFalse("feature/prueba" in deleted.branches)
    }

    @Test
    fun invalidBranchNamesAreRejected() {
        val project = temporaryFolder.newFolder("invalid-branch")
        val manager = GitRepositoryManager(project)
        manager.initialize()

        val error = runCatching { manager.createBranch("bad name") }.exceptionOrNull()

        assertTrue(error is IllegalArgumentException)
    }



    @Test
    fun stageAllStagesTrackedFileDeletions() {
        val project = temporaryFolder.newFolder("stage-deletions")
        val manager = GitRepositoryManager(project)
        manager.initialize()
        val tracked = project.resolve("borrar.zor")
        tracked.writeText("mostrar 1\n")
        manager.stageAll()
        manager.commit("archivo inicial")

        assertTrue(tracked.delete())
        assertTrue(manager.snapshot().changes.any { it.path == "borrar.zor" && it.status == "Eliminado localmente" })

        val staged = manager.stageAll()

        assertTrue(staged.changes.any { it.path == "borrar.zor" && it.status == "Eliminado · preparado" })
        // Staging the same deletion again must be safe and idempotent.
        val stagedAgain = manager.stageAll()
        assertTrue(stagedAgain.changes.any { it.path == "borrar.zor" && it.status == "Eliminado · preparado" })
    }

    @Test
    fun stageAlreadyPreparedDeletionDoesNotRunGitRmAgain() {
        val project = temporaryFolder.newFolder("stage-prepared-deletion")
        val manager = GitRepositoryManager(project)
        manager.initialize()
        val tracked = project.resolve("borrar.zor")
        tracked.writeText("contenido\n")
        manager.stageAll()
        manager.commit("base")
        assertTrue(tracked.delete())

        val firstStage = manager.stageAll()
        assertTrue(firstStage.changes.any { it.path == "borrar.zor" && it.status == "Eliminado · preparado" })

        val secondStage = manager.stage("borrar.zor")
        assertTrue(secondStage.changes.any { it.path == "borrar.zor" && it.status == "Eliminado · preparado" })
    }

    @Test
    fun stageRejectsTraversalAndGitMetadataPaths() {
        val project = temporaryFolder.newFolder("unsafe-paths")
        val manager = GitRepositoryManager(project)
        manager.initialize()

        assertTrue(runCatching { manager.stage("../secret.txt") }.exceptionOrNull() is IllegalArgumentException)
        assertTrue(runCatching { manager.stage("..\\secret.txt") }.exceptionOrNull() is IllegalArgumentException)
        assertTrue(runCatching { manager.stage(".git/config") }.exceptionOrNull() is IllegalArgumentException)
    }

    @Test
    fun cloneReplacementKeepsPreviousProjectAsRecoverableBackup() {
        val parent = temporaryFolder.newFolder("clone-replacement")
        val project = parent.resolve("project").apply { mkdirs() }
        val staging = parent.resolve("project-clone-staging").apply { mkdirs() }
        val backup = parent.resolve("project-previous-test")

        project.resolve("local-only.txt").writeText("datos anteriores")
        staging.resolve("README.md").writeText("repositorio remoto")

        GitRepositoryManager(project).activateClone(staging, backup)

        assertEquals("repositorio remoto", project.resolve("README.md").readText())
        assertTrue(backup.resolve("local-only.txt").exists())
        assertEquals("datos anteriores", backup.resolve("local-only.txt").readText())
    }

    @Test
    fun cloneReplacementLeavesPreviousProjectUntouchedWhenStagingIsMissing() {
        val parent = temporaryFolder.newFolder("clone-rollback")
        val project = parent.resolve("project").apply { mkdirs() }
        val staging = parent.resolve("missing-staging")
        val backup = parent.resolve("project-previous-test")
        project.resolve("local-only.txt").writeText("datos anteriores")

        val error = runCatching {
            GitRepositoryManager(project).activateClone(staging, backup)
        }.exceptionOrNull()

        assertTrue(error is IllegalStateException)
        assertEquals("datos anteriores", project.resolve("local-only.txt").readText())
        assertFalse(backup.exists())
    }

    @Test
    fun cloneRejectsEmbeddedCredentialsBeforeNetworkAccess() {
        val project = temporaryFolder.newFolder("clone-credentials")
        val manager = GitRepositoryManager(project)

        val error = runCatching {
            manager.cloneRepository("https://user:secret@example.com/repo.git")
        }.exceptionOrNull()

        assertTrue(error is IllegalArgumentException)
        assertFalse(project.resolve(".git").exists())
    }

    @Test
    fun cloneRejectsNonHttpsUrlsBeforeNetworkAccess() {
        val project = temporaryFolder.newFolder("clone")
        val manager = GitRepositoryManager(project)

        val error = runCatching { manager.cloneRepository("http://example.com/repo.git") }.exceptionOrNull()

        assertTrue(error is IllegalArgumentException)
        assertFalse(project.resolve(".git").exists())
    }
}
