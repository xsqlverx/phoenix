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
import java.util.UUID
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
            MaterialTheme(colorScheme=darkColorScheme()){
                Surface(Modifier.fillMaxSize()){
                    Column(Modifier.verticalScroll(rememberScrollState()).padding(26.dp)){
                        Text("Save PDF   /   S2",style=MaterialTheme.typography.headlineMedium)
                        Text("Up to 10 MB. A copy goes to Documents / Phoenix on your paired PC.")
                        val scope=rememberCoroutineScope()
                        var busy by remember{mutableStateOf(false)}
                        semester.forEach{c->
                            OutlinedButton(enabled=!busy,onClick={
                                busy=true
                                scope.launch{
                                    val saved=runCatching{withContext(Dispatchers.IO){
                                        val dir=folder(c).apply{mkdirs()}
                                        val id=UUID.randomUUID().toString().replace("-","")
                                        val temp=File(dir,"$id.part")
                                        try{
                                            contentResolver.openInputStream(uri)!!.buffered().use{input->
                                                val head=ByteArray(5)
                                                DataInputStream(input).readFully(head)
                                                require(head.decodeToString()=="%PDF-")
                                                temp.outputStream().use{out->
                                                    out.write(head)
                                                    var total=5
                                                    val buf=ByteArray(32768)
                                                    while(true){
                                                        val n=input.read(buf)
                                                        if(n<0)break
                                                        total+=n
                                                        require(total<=10_000_000)
                                                        out.write(buf,0,n)
                                                    }
                                                }
                                            }
                                            check(temp.renameTo(File(dir,"$id.pdf")))
                                        }finally{temp.delete()}
                                    }}.isSuccess
                                    Toast.makeText(this@ReceivePdf,if(saved)"Saved · queued for sync" else "Cannot read PDF or over 10 MB",Toast.LENGTH_LONG).show()
                                    if(saved)finish() else busy=false
                                }
                            }){Text(c.name)}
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
    Text("Materials   ·   Share a PDF to Phoenix")
    val sync by Link.status.collectAsState()
    val files by produceState<List<File>>(emptyList(),sync,c){value=withContext(Dispatchers.IO){ctx.filesFor(c)}}
    files.forEach{f->
        val name="${c.code}-${f.name.take(6)}.pdf"
        TextButton(onClick={selected=f;export.launch(name)}){Text("Save copy   ·   $name   ·   ${f.length()/1000} KB")}
    }
}

internal suspend fun sendPending(ctx:Context,host:String,key:String)=coroutineScope{
    val prefs=ctx.getSharedPreferences("delivered",0)
    val target=java.security.MessageDigest.getInstance("SHA-256").digest(key.toByteArray()).take(8).joinToString()
    for(c in semester)for(file in ctx.filesFor(c)){
        val id=file.nameWithoutExtension
        if(prefs.getString(id,null)==target)continue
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
                val encrypted=Agenda.cipher(Cipher.ENCRYPT_MODE,key,nonce,aad).doFinal(file.readBytes())
                out.writeInt((12+encrypted.size) or Int.MIN_VALUE)
                out.write(nonce)
                out.write(encrypted)
                out.write((c.code+id).toByteArray())
                out.flush()
                val len=input.readInt()
                require(len in 28..1024)
                Agenda.open(ByteArray(len).also{input.readFully(it)},key,"PhoenixPDF/1/ok/$challenge".toByteArray()+nonce)
                prefs.edit().putString(id,target).apply()
            }finally{timeout.cancel()}
        }
    }
}
