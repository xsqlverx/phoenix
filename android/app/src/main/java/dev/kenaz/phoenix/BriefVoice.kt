package dev.kenaz.phoenix

import android.content.Context
import android.os.Handler
import android.os.Looper
import android.speech.tts.TextToSpeech
import android.speech.tts.UtteranceProgressListener
import androidx.compose.runtime.*
import java.util.Locale

// Speak one transcript line at a time. A paused line restarts on resume.
internal class BriefVoice(private val lines:List<String>) {
    private val main=Handler(Looper.getMainLooper())
    private var engine:TextToSpeech?=null
    private var generation=0
    private var ready=false
    var position by mutableIntStateOf(0)
        private set
    var playing by mutableStateOf(false)
        private set
    var status by mutableStateOf("")
        private set

    fun play(context:Context){
        if(playing)return
        playing=true
        if(ready){speak();return}
        status="Preparing offline voice…"
        val ticket=++generation
        try {
            engine=TextToSpeech(context.applicationContext){result->
                main.post {
                    if(ticket!=generation)return@post
                    val tts=engine ?: return@post
                    val configured=runCatching {
                        check(result==TextToSpeech.SUCCESS)
                        val voice=tts.voices.orEmpty().filter {
                            it.locale.language=="en" && !it.isNetworkConnectionRequired &&
                                TextToSpeech.Engine.KEY_FEATURE_NOT_INSTALLED !in it.features.orEmpty()
                        }.sortedWith(compareBy({it.locale.country!=Locale.getDefault().country},{-it.quality},{it.name}))
                            .firstOrNull{tts.setVoice(it)==TextToSpeech.SUCCESS}
                        check(voice!=null && tts.voice?.name==voice.name)
                        tts.setOnUtteranceProgressListener(object:UtteranceProgressListener(){
                            override fun onStart(id:String){}
                            override fun onError(id:String){main.post{if(id==generation.toString())fail()}}
                            override fun onDone(id:String){
                                main.post {
                                    if(id!=generation.toString() || !playing)return@post
                                    if(position+1<lines.size){position++;speak()}
                                    else stop()
                                }
                            }
                        })
                    }
                    if(configured.isFailure)fail()
                    else {ready=true;status="";speak()}
                }
            }
        }catch(_:Exception){fail()}
    }

    private fun speak(){
        val id=(++generation).toString()
        if(engine?.speak(lines[position].replace(" · ",", "),TextToSpeech.QUEUE_FLUSH,null,id)!=TextToSpeech.SUCCESS)fail()
    }

    fun pause(){
        generation++
        playing=false
        status=""
        if(ready)engine?.stop() else release()
    }

    fun stop(){
        pause()
        position=0
    }

    private fun fail(){
        release()
        status="Offline narration unavailable. Check that an English voice is installed in Android text-to-speech settings."
    }

    fun release(){
        generation++
        playing=false
        ready=false
        engine?.shutdown()
        engine=null
    }
}
