package dev.vambella.zorstudio.git

import android.content.Context
import android.security.keystore.KeyGenParameterSpec
import android.security.keystore.KeyProperties
import android.util.Base64
import java.security.KeyStore
import javax.crypto.Cipher
import javax.crypto.KeyGenerator
import javax.crypto.SecretKey
import javax.crypto.spec.GCMParameterSpec

data class GitCredentials(val username: String, val token: String)

class SecureGitCredentials(context: Context) {
    private val preferences = context.applicationContext.getSharedPreferences("git_credentials_secure", Context.MODE_PRIVATE)
    private val alias = "zor_studio_git_credentials_v1"

    fun save(credentials: GitCredentials) {
        require(credentials.username.isNotBlank()) { "El usuario Git no puede estar vacío." }
        require(credentials.token.isNotBlank()) { "El token Git no puede estar vacío." }
        require(
            !credentials.username.contains('\n') && !credentials.username.contains('\r') &&
                !credentials.token.contains('\n') && !credentials.token.contains('\r')
        ) {
            "Las credenciales contienen caracteres no válidos."
        }
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(Cipher.ENCRYPT_MODE, getOrCreateKey())
        val plain = (credentials.username + "\n" + credentials.token).toByteArray(Charsets.UTF_8)
        val encrypted = cipher.doFinal(plain)
        preferences.edit()
            .putString("iv", Base64.encodeToString(cipher.iv, Base64.NO_WRAP))
            .putString("value", Base64.encodeToString(encrypted, Base64.NO_WRAP))
            .apply()
    }

    fun load(): GitCredentials? {
        val ivText = preferences.getString("iv", null)
        val valueText = preferences.getString("value", null)
        if (ivText == null && valueText == null) return null
        check(ivText != null && valueText != null) {
            "El almacenamiento de credenciales Git está incompleto. Vuelve a guardar tus credenciales."
        }
        val key = getExistingKey()
        val cipher = Cipher.getInstance("AES/GCM/NoPadding")
        cipher.init(
            Cipher.DECRYPT_MODE,
            key,
            GCMParameterSpec(128, Base64.decode(ivText, Base64.NO_WRAP))
        )
        val plain = cipher.doFinal(Base64.decode(valueText, Base64.NO_WRAP)).toString(Charsets.UTF_8)
        val separator = plain.indexOf('\n')
        require(separator > 0 && separator < plain.lastIndex) { "No se pudieron leer las credenciales guardadas." }
        return GitCredentials(plain.substring(0, separator), plain.substring(separator + 1))
    }

    fun clear() {
        preferences.edit().clear().apply()
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        if (keyStore.containsAlias(alias)) keyStore.deleteEntry(alias)
    }

    private fun getExistingKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        return keyStore.getKey(alias, null) as? SecretKey
            ?: throw IllegalStateException("La clave segura de Git ya no está disponible. Vuelve a guardar tus credenciales.")
    }

    private fun getOrCreateKey(): SecretKey {
        val keyStore = KeyStore.getInstance("AndroidKeyStore").apply { load(null) }
        (keyStore.getKey(alias, null) as? SecretKey)?.let { return it }
        val generator = KeyGenerator.getInstance(KeyProperties.KEY_ALGORITHM_AES, "AndroidKeyStore")
        generator.init(
            KeyGenParameterSpec.Builder(
                alias,
                KeyProperties.PURPOSE_ENCRYPT or KeyProperties.PURPOSE_DECRYPT
            )
                .setBlockModes(KeyProperties.BLOCK_MODE_GCM)
                .setEncryptionPaddings(KeyProperties.ENCRYPTION_PADDING_NONE)
                .setKeySize(256)
                .build()
        )
        return generator.generateKey()
    }
}
