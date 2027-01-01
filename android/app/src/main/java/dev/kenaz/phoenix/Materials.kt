package dev.kenaz.phoenix

import android.content.Context
import android.content.Intent
import android.net.Uri
import android.os.Bundle
import android.widget.Toast
import androidx.activity.ComponentActivity
import androidx.activity.compose.setContent
import androidx.activity.compose.rememberLauncherForActivityResult
import androidx.activity.result.contract.ActivityResultContracts
import androidx.compose.foundation.layout.*
import androidx.compose.foundation.verticalScroll
import androidx.compose.foundation.rememberScrollState
import androidx.compose.material3.*
import androidx.compose.runtime.*
import androidx.compose.ui.Modifier
import androidx.compose.ui.platform.LocalContext
import androidx.compose.ui.unit.dp
import java.io.*
import java.net.*
import java.security.SecureRandom
import java.security.MessageDigest
import org.json.JSONObject
import javax.crypto.Cipher
import kotlinx.coroutines.*

private fun Context.folder(c:Course)=File(noBackupFilesDir,c.code)
private fun Context.filesFor(c:Course)=folder(c).listFiles()?.filter{it.extension=="pdf"}?.sortedByDescending{it.lastModified()}.orEmpty()

class ReceivePdf:ComponentActivity(){
    @Suppress("DEPRECATION")
    override fun onCreate(savedInstanceState:Bundle?){
        super.onCreate(savedInstanceState)
        val uri=intent.getParcelableExtra<Uri>(Intent.EXTRA_STREAM)
        if(intent.action!=Intent.ACTION_SEND||uri==null||uri.scheme!="content"||
            checkCallingOrSelfUriPermission(uri,Intent.FLAG_GRANT_READ_URI_PERMISSION)!=android.content.pm.PackageManager.PERMISSION_GRANTED){
            finish()
            return
        }
        setContent{
            MaterialTheme(colorScheme=PhoenixColorScheme){
                Surface(Modifier.fillMaxSize(),color=PhoenixPalette.Bg,contentColor=PhoenixPalette.TextPrimary){
                    Column(Modifier.verticalScroll(rememberScrollState()).safeDrawingPadding().padding(24.dp),
                        verticalArrangement=Arrangement.spacedBy(10.dp)){
                        Text("Save PDF · S2",style=MaterialTheme.typography.headlineMedium,color=PhoenixPalette.TextPrimary)
                        Text("Up to 10 MB. Sync keeps both devices’ PDFs under Documents / Phoenix by course.",
                            color=PhoenixPalette.TextSecondary,style=MaterialTheme.typography.bodySmall)
                        val scope=rememberCoroutineScope()
                        var busy by remember{mutableStateOf(false)}
                        semester.forEach{c->
                            OutlinedButton(enabled=!busy,modifier=Modifier.fillMaxWidth(),onClick={
                                busy=true
                                scope.launch{
                                    val saved=runCatching{withContext(Dispatchers.IO){
                                        val displayName=runCatching{
                                            contentResolver.query(uri,arrayOf(android.provider.OpenableColumns.DISPLAY_NAME),null,null,null)?.use{cur->
                                                if(cur.moveToFirst())cur.getString(0) else null
                                            }
                                        }.getOrNull()
                                        val bytes=contentResolver.openInputStream(uri)!!.use{readPdf(it)}
                                        storeMaterial(this@ReceivePdf,c,bytes,displayName)
                                    }}.isSuccess
                                    Toast.makeText(this@ReceivePdf,if(saved)"Saved · queued for sync" else "Cannot read PDF or over 10 MB",Toast.LENGTH_LONG).show()
                                    if(saved)finish() else busy=false
                                }
                            }){Text(c.name,color=PhoenixPalette.Sky)}
                        }
                    }
                }
            }
        }
    }
}

@Composable
internal fun Materials(c:Course){
    val ctx=LocalContext.current
    var selected by remember{mutableStateOf<File?>(null)}
    val scope=rememberCoroutineScope()
    val export=rememberLauncherForActivityResult(ActivityResultContracts.CreateDocument("application/pdf")){uri->
        val file=selected
        if(uri!=null && file!=null)scope.launch{
            val ok=runCatching{withContext(Dispatchers.IO){
                file.inputStream().use{input->ctx.contentResolver.openOutputStream(uri)!!.use{input.copyTo(it)}}
            }}.isSuccess
            Toast.makeText(ctx,if(ok)"Saved PDF" else "Export failed",Toast.LENGTH_SHORT).show()
        }
    }
    Text("Materials · Share a PDF to Phoenix",color=PhoenixPalette.TextPrimary)
    Text("PC folder · Documents / Phoenix / "+c.code,style=MaterialTheme.typography.bodySmall,color=PhoenixPalette.TextSecondary)
    Text("Copies sync both ways. Deleting one copy won't remove the other.",style=MaterialTheme.typography.bodySmall,color=PhoenixPalette.TextMuted)
    val sync by Link.status.collectAsState()
    val files by produceState<List<File>>(emptyList(),sync,c){value=withContext(Dispatchers.IO){index(ctx,c).values.toList()}}
    files.forEach{f->
        val label=ctx.getSharedPreferences("pdf-names",0).getString(c.code+f.name,null)
        val name=(label?.removeSuffix(".pdf")?:c.code)+"-"+f.name.take(8)+".pdf"
        TextButton(onClick={selected=f;export.launch(name)}){Text("Save copy · $name · ${f.length()/1000} KB",color=PhoenixPalette.Sky)}
    }
}

internal suspend fun legacyPush(ctx:Context,host:String,key:String)=coroutineScope{
    val prefs=ctx.getSharedPreferences("delivered",0)
    val target=java.security.MessageDigest.getInstance("SHA-256").digest(key.toByteArray()).take(8).joinToString()
    for(c in semester)for(file in ctx.filesFor(c)){
        if(Link.current.value?.host!=host||Link.current.value?.code!=key)return@coroutineScope
        val id=file.nameWithoutExtension.take(32)
        if(!tokenPattern.matches(id))continue
        if(prefs.getString(c.code+id,prefs.getString(id,null))==target)continue
        Socket().use{socket->
            val timeout=launch(Dispatchers.Default){delay(55_000);runCatching{socket.close()}}
            try{
                socket.soTimeout=10000
                socket.connect(InetSocketAddress(Link.address(host),47163),3500)
                val input=DataInputStream(socket.getInputStream())
                val out=DataOutputStream(socket.getOutputStream())
                val challenge=ByteArray(32).also{input.readFully(it)}.decodeToString()
                require(tokenPattern.matches(challenge))
                val nonce=ByteArray(12).also{SecureRandom().nextBytes(it)}
                val aad="PhoenixPDF/1/$challenge/${c.code}/$id".toByteArray()
                val encrypted=Agenda.cipher(Cipher.ENCRYPT_MODE,key,nonce,aad).doFinal(file.inputStream().use(::readPdf))
                out.writeInt((12+encrypted.size) or Int.MIN_VALUE)
                out.write(nonce)
                out.write(encrypted)
                out.write((c.code+id).toByteArray())
                out.flush()
                val len=input.readInt()
                require(len in 28..1024)
                Agenda.open(ByteArray(len).also{input.readFully(it)},key,"PhoenixPDF/1/ok/$challenge".toByteArray()+nonce)
                prefs.edit().putString(c.code+id,target).apply()
            }finally{timeout.cancel()}
        }
    }
}

private const val PDF_MAX=10_000_000
private val fileLock=Any()
private val hashes=mutableMapOf<String,String>()
private val hex="0123456789abcdef"

private fun hash(bytes:ByteArray):String=buildString(64){
    MessageDigest.getInstance("SHA-256").digest(bytes).forEach{
        val b=it.toInt() and 255
        append(hex[b ushr 4])
        append(hex[b and 15])
    }
}

private fun readPdf(input:InputStream):ByteArray {
    val out=ByteArrayOutputStream()
    val buf=ByteArray(32768)
    while(true){
        val n=input.read(buf)
        if(n<0)break
        require(out.size()+n<=PDF_MAX)
        out.write(buf,0,n)
    }
    return out.toByteArray().also{requirePdf(it)}
}

private fun requirePdf(bytes:ByteArray){
    require(bytes.size in 5..PDF_MAX && bytes.copyOf(5).decodeToString()=="%PDF-")
}

// Also index UUID-named files received by earlier previews without renaming them.
private fun index(ctx:Context,c:Course):Map<String,File> = synchronized(fileLock){
    val entries=mutableMapOf<String,File>()
    for(f in ctx.filesFor(c)){
        if(f.length() !in 5L..PDF_MAX.toLong())continue
        val key=f.path+"|"+f.length()+"|"+f.lastModified()
        val digest=try{
            hashes.getOrPut(key){hash(f.inputStream().use(::readPdf))}
        }catch(_:IOException){continue}catch(_:IllegalArgumentException){continue}
        entries.putIfAbsent(c.code+digest,f)
    }
    entries
}

private fun storeMaterial(ctx:Context,c:Course,bytes:ByteArray,label:String?=null)=synchronized(fileLock){
    requirePdf(bytes)
    val digest=hash(bytes)
    val existing=index(ctx,c)[c.code+digest]
    if(existing!=null)return@synchronized
    val dir=ctx.folder(c).apply{mkdirs()}
    val temp=File.createTempFile("pdf-",".part",dir)
    try{
        FileOutputStream(temp).use{out->out.write(bytes);out.fd.sync()}
        var dest=File(dir,"$digest.pdf")
        if(dest.exists())dest=File(dir,"$digest-${java.util.UUID.randomUUID()}.pdf")
        check(temp.renameTo(dest))
        val safe=label?.substringBeforeLast('.')?.filter{it.isLetterOrDigit()||it in " -_"}?.take(60)
        if(!safe.isNullOrBlank() && !safe.matches(Regex("[0-9a-f]{32,}"))){
            ctx.getSharedPreferences("pdf-names",0).edit().putString(c.code+dest.name,"$safe.pdf").apply()
        }
    }finally{temp.delete()}
}

// The two high bits select PDF v2. All other calendar and legacy frames remain unchanged.
private suspend fun pdfRpc(host:String,key:String,request:ByteArray):ByteArray=coroutineScope{
    Socket().use{socket->
        val deadline=launch(Dispatchers.Default){delay(55000);runCatching{socket.close()}}
        try{
            socket.soTimeout=45000
            socket.connect(InetSocketAddress(Link.address(host),47163),3500)
            val input=DataInputStream(socket.getInputStream())
            val output=DataOutputStream(socket.getOutputStream())
            val challenge=ByteArray(32).also{input.readFully(it)}.decodeToString()
            require(tokenPattern.matches(challenge))
            val nonce=ByteArray(12).also{SecureRandom().nextBytes(it)}
            val aad="PhoenixPDF/2/request/$challenge".toByteArray()
            val body=Agenda.cipher(Cipher.ENCRYPT_MODE,key,nonce,aad).doFinal(request)
            output.writeInt((body.size+12) or 0xc0000000.toInt())
            output.write(nonce)
            output.write(body)
            output.flush()
            val len=input.readInt()
            require(len in 28..(PDF_MAX+28))
            val responseNonce=ByteArray(12).also{input.readFully(it)}
            val response=ByteArray(len-12).also{input.readFully(it)}
            val context="PhoenixPDF/2/response/$challenge".toByteArray()+nonce
            Agenda.cipher(Cipher.DECRYPT_MODE,key,responseNonce,context).doFinal(response)
        }finally{deadline.cancel()}
    }
}

internal suspend fun sendPending(ctx:Context,host:String,key:String,pdfVersion:Int=2){
    fun paired()=Link.current.value?.let{it.host==host&&it.code==key}==true
    check(paired())
    val manifest=JSONObject(pdfRpc(host,key,"L".toByteArray()).decodeToString())
    val remote=manifest.keys().asSequence().toSet()
    val local=semester.flatMap{index(ctx,it).entries}.associate{it.key to it.value}
    val missing=(remote-local.keys)+(local.keys-remote)
    val namesPrefs=ctx.getSharedPreferences("pdf-names",0)
    var failures=0
    for(id in missing){
        currentCoroutineContext().ensureActive()
        check(paired())
        val c=semester.firstOrNull{it.code==id.take(9)}?:continue
        if(id.length!=73||id.drop(9).any{it !in hex})continue
        try{
            val f=local[id]
            if(f==null){
                val bytes=pdfRpc(host,key,("G"+id).toByteArray())
                check(paired()&&c.code+hash(bytes)==id)
                storeMaterial(ctx,c,bytes,manifest.optString(id))
            }else{
                val bytes=f.inputStream().use(::readPdf)
                check(c.code+hash(bytes)==id)
                val labelBytes=if(pdfVersion>=3){
                    namesPrefs.getString(c.code+f.name,null)
                        ?.removeSuffix(".pdf")
                        ?.trim()
                        ?.take(60)
                        ?.toByteArray(Charsets.UTF_8)
                        ?.takeIf{it.isNotEmpty()&&it.size<=120}
                }else null
                val request=if(labelBytes!=null){
                    val header=ByteArray(2)
                    header[0]=((labelBytes.size ushr 8) and 0xff).toByte()
                    header[1]=(labelBytes.size and 0xff).toByte()
                    ("N"+id).toByteArray()+header+labelBytes+bytes
                }else{
                    ("P"+id).toByteArray()+bytes
                }
                val ack=pdfRpc(host,key,request)
                check(ack.decodeToString()=="OK")
            }
        }catch(e:CancellationException){throw e}
        catch(e:Exception){
            if(++failures>=3)throw e
        }
    }
    check(failures==0)
}
