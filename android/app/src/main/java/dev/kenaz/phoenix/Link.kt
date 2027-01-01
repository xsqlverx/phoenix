package dev.kenaz.phoenix

import android.content.Context
import androidx.work.*
import java.io.DataInputStream
import java.io.DataOutputStream
import java.net.InetAddress
import java.net.InetSocketAddress
import java.net.Socket
import java.util.concurrent.TimeUnit
import kotlinx.coroutines.*
import kotlinx.coroutines.sync.Mutex
import kotlinx.coroutines.sync.withLock
import kotlinx.coroutines.flow.MutableStateFlow

// All foreground and scheduled commits re-read under the same process lock.
// Network I/O never holds that lock or replaces an edit made while waiting.
internal object Link {
    private val disk = Mutex()
    private val transfer = Mutex()
    val current = MutableStateFlow<Study?>(null)
    val status = MutableStateFlow("Offline")
    internal fun address(host: String): InetAddress {
        val parts = host.split('.').map { it.toInt() }
        require(parts.size == 4 && parts[0] == 100 && parts[1] in 64..127 && parts.all { it in 0..255 })
        return InetAddress.getByAddress(parts.map { it.toByte() }.toByteArray())
    }
    suspend fun snapshot(ctx:Context)=withContext(Dispatchers.IO){disk.withLock{StudyStore(ctx).read().agenda}}
    suspend fun load(ctx: Context) = withContext(Dispatchers.IO) {
        disk.withLock { current.value = StudyStore(ctx).read() }
    }
    suspend fun update(ctx: Context, backupBefore: Boolean = false, edit: (Study) -> Study) = withContext(Dispatchers.IO) {
        disk.withLock {
            val store = StudyStore(ctx)
            val previous = store.read()
            val next = edit(previous)
            if (next != previous) {
                if (backupBefore) store.snapshotBeforeRestore()
                store.save(next)
            }
            current.value = next
        }
    }
    fun schedule(ctx: Context, enabled: Boolean) {
        val wm = WorkManager.getInstance(ctx)
        if (!enabled) wm.cancelUniqueWork("phoenix-sync")
        else {
            val work = PeriodicWorkRequestBuilder<SyncWorker>(15, TimeUnit.MINUTES)
                .setConstraints(Constraints.Builder().setRequiredNetworkType(NetworkType.CONNECTED).build()).build()
            wm.enqueueUniquePeriodicWork("phoenix-sync", ExistingPeriodicWorkPolicy.KEEP, work)
        }
    }
    private suspend fun exchange(host: String, key: String, agenda: Agenda): Pair<Agenda,Int> = coroutineScope {
        Socket().use { socket ->
            val deadline = launch(Dispatchers.Default) {
                delay(18_000)
                runCatching { socket.close() }
            }
            try {
                exchangeOn(socket, host, key, agenda)
            } finally {
                deadline.cancel()
            }
        }
    }
    private fun exchangeOn(socket: Socket, host: String, key: String, agenda: Agenda): Pair<Agenda,Int> {
            socket.soTimeout = 7500
            socket.connect(InetSocketAddress(address(host), 47163), 3500)
            val input = DataInputStream(socket.getInputStream())
            val output = DataOutputStream(socket.getOutputStream())
            val nonce = ByteArray(32).also { input.readFully(it) }.decodeToString()
            require(tokenPattern.matches(nonce))
            val body = agenda.seal(key, "PhoenixSync/1/push/$nonce".toByteArray())
            output.writeInt(body.size)
            output.write(body)
            output.flush()
            val len = input.readInt()
            require(len in 28..LIMIT)
            val response = ByteArray(len).also { input.readFully(it) }
            val context = "PhoenixSync/1/pull/$nonce".toByteArray() + body.copyOf(12)
            val json=Agenda.decode(response,key,context)
            return Agenda.parse(json) to json.optInt("pdf_version",1)
    }
    suspend fun sync(ctx: Context, newHost: String? = null, newKey: String? = null): Boolean =
        withContext(Dispatchers.IO) {
            transfer.withLock {
                try {
                    val old = disk.withLock { StudyStore(ctx).read() }
                    val host = newHost ?: old.host
                    if (host.isEmpty()) { status.value = "Sync off"; return@withLock true }
                    val code = newKey?.ifBlank { old.code } ?: old.code
                    require(tokenPattern.matches(code))
                    status.value = "Syncing…"
                    val (incoming,pdfVersion) = exchange(host, code, old.agenda)
                    update(ctx) { latest ->
                        check(old.host == latest.host && old.code == latest.code)
                        latest.copy(host = host, code = code, lastSync = System.currentTimeMillis(),
                            agenda = latest.agenda.merge(incoming))
                    }
                    if (newHost != null) schedule(ctx,true)
                    status.value = try {
                        if(pdfVersion>=2){
                            sendPending(ctx,host,code,pdfVersion)
                            "Synced"
                        }else{
                            legacyPush(ctx,host,code)
                            "Synced · PC supports PDF upload only"
                        }
                    } catch(e:CancellationException){throw e}
                    catch(_:Exception){"Synced · PDF pending"}
                    true
                } catch (e: CancellationException) { throw e }
                catch (_: Exception) {
                    status.value = if (newHost == null) "Offline · saved locally" else "Check PC address, code and Tailscale"
                    false
                }
            }
        }
}

@androidx.annotation.Keep
class SyncWorker(ctx: Context, params: WorkerParameters) : CoroutineWorker(ctx, params) {
    override suspend fun doWork(): Result =
        if (Link.sync(applicationContext)) Result.success() else Result.retry()
}
