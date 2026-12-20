package dev.kenaz.phoenix

import android.app.Application
import androidx.work.Configuration
import java.io.File

class PhoenixApplication : Application(), Configuration.Provider {
    override val workManagerConfiguration: Configuration by lazy { Configuration.Builder().build() }

    internal val report get() = File(noBackupFilesDir, "last-failure")

    override fun onCreate() {
        super.onCreate()
        val original = Thread.getDefaultUncaughtExceptionHandler() ?: return
        Thread.setDefaultUncaughtExceptionHandler { thread, failure ->
            try {
                // Only exception types and frame locations. Never capture messages, inputs or keys.
                val cause = generateSequence(failure) { it.cause }.take(8).last()
                val frames = cause.stackTrace
                val app = frames.filter { it.className.startsWith("dev.kenaz.phoenix.") }
                report.writeText(cause.javaClass.name + "\n" +
                    (frames.take(4) + app.take(5)).distinct().joinToString("\n") {
                        "${it.className}.${it.methodName} (${it.lineNumber})"
                    })
            } catch (_: Throwable) {
                // Preserve Android's original crash handling.
            } finally {
                original.uncaughtException(thread, failure)
            }
        }
    }
}
