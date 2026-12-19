import { useEffect, useRef, useState } from "react"
import { createRoot } from "react-dom/client"

const pages = [
  ["Today","\uE80F","Good morning,","there.","25 minutes until your next class","UP NEXT","09:10","Discrete Mathematics","Module 1 · Propositional logic"],
  ["Calendar","\uE787","Your day,","Monday.","One of six periods complete","NEXT BREAK","20 MIN","Free time","Classes resume at 11:55"],
  ["Library","\uE8F1","Your","library.","Semester 2 · 8 subjects","RECENTLY OPENED","PDF","Physics for Information Science","Module 1 · Page 12"],
  ["Review","\uE72C","Ready for","a recap?","Five questions due today","QUICK RECALL","5 MIN","Programming in C","Operators and expressions"]
]
declare global {
  interface Window {
    switchTab: (i:number) => void
    __TAURI__: {core: {invoke: (name:string) => Promise<void>}}
  }
}

function App() {
  const canvas = useRef<HTMLCanvasElement>(null)
  const [active,setActive] = useState(0)
  useEffect(() => {
    const el = canvas.current!
    const ctx = el.getContext("2d",{alpha:false})!
    let w=0,h=0, frame=0, last=-1, active=0, from=0, lens=0, changed=-1000, ready=false
    const motion = matchMedia("(prefers-reduced-motion: reduce)")
    const label = (s:string,x:number,y:number,size:number,color:string,face="Segoe UI",weight=400,center=false) => {
      ctx.font = weight+" "+size+"px '"+face+"'"
      ctx.textAlign=center?"center":"left"
      ctx.textBaseline="middle"
      ctx.fillStyle=color
      ctx.fillText(s,x,y)
    }
    const pill = (x:number,y:number,width:number,height:number,r:number,fill:string|CanvasGradient,border:string) => {
      ctx.beginPath()
      ctx.roundRect(x,y,width,height,r)
      ctx.fillStyle=fill
      ctx.fill()
      ctx.lineWidth=1
      ctx.strokeStyle=border
      ctx.stroke()
    }
    function draw(now:number) {
      const t=motion.matches?0:now/1000, a=Math.sin(.65*t), b=Math.sin(.93*t)
      const u=motion.matches?1:Math.min(1,(now-changed)/420)
      lens=active+(from-active)*(1-u)**3
      ctx.fillStyle="#000"
      ctx.fillRect(0,0,w,h)
      for (const [x,y,r,c] of [[.76,.57,.48,"#6f17e2"],[.16,.67,.35,"#350c68"],[.55,1,.35,"#401482"]] as const) {
        const glow=ctx.createRadialGradient(w*x,h*y,0,w*x,h*y,h*r)
        glow.addColorStop(0,c)
        glow.addColorStop(1,c+"00")
        ctx.fillStyle=glow
        ctx.fillRect(0,0,w,h)
      }
      ctx.lineWidth=.72
      for(let i=0;i<115;i++){
        const f=i/115
        ctx.beginPath()
        ctx.moveTo(0,h*(.56+f*.18+.023*a))
        ctx.bezierCurveTo(w*(.35+.07*b),h*(.58-f*.23+.077*b),w*(.68-.06*a),h*(.30+f*.48-.081*a),w,h*(.39+f*.10+.035*b))
        ctx.strokeStyle="rgba(217,185,255,"+(.04+.44*(1-f)**8)+")"
        ctx.stroke()
      }
      const mid=w/2, cy=h-63
      // The lower ribbon bends toward the curved ends of the glass capsule.
      for(let i=0;i<26;i++){
        const dy=i-13
        ctx.beginPath()
        ctx.moveTo(0,h-20-i)
        ctx.bezierCurveTo(mid-270,cy-60+30*a,mid-214,cy+dy,mid-180,cy+dy)
        ctx.bezierCurveTo(mid-157,cy+dy*1.7,mid-160,cy-20+dy+b*10,mid,cy+dy*.65+a*11)
        ctx.bezierCurveTo(mid+160,cy+24+dy+b*10,mid+157,cy+dy*1.7,mid+180,cy+dy)
        ctx.bezierCurveTo(mid+230,cy+dy,mid+260,cy-60+b*30,w,h-99+i)
        ctx.strokeStyle="rgba(196,148,255,"+(.12*(1-i/26))+")"
        ctx.stroke()
      }
      const x=w*.065
      ctx.beginPath()
      for(const [px,py] of [[1,4],[13,12],[16,20],[19,12],[31,4],[26,14],[16,28],[6,14],[1,4]]) ctx.lineTo(x+px,26+py)
      ctx.fillStyle="#c198ff"
      ctx.fill()
      label("P H O E N I X",x+42,42,13,"#faf8ff","Segoe UI",600)
      label("MON · 08:45",w-x-96,42,14,"#c0b9cb","Consolas")
      const p=pages[active], shift=12*(1-u)**3
      const y=h*.24
      ctx.globalAlpha=1-.65*(1-u)**3
      label(p[2],x+shift,y,45,"#aca7b4","Segoe UI Light")
      label(p[3],x+shift,y+51,45,"#faf8ff","Segoe UI Light")
      label(p[4],x+shift,y+106,16,"#cdc6d9")
      const cx=w-x-308+shift, top=h*.54
      pill(cx,top,308,130,24,"#191020db","#ffffff38")
      label(p[5],cx+22,top+29,13,"#ddc6ff","Consolas")
      label(p[6],cx+234,top+29,13,"#ddc6ff","Consolas")
      label(p[7],cx+22,top+65,18,"#faf8ff","Segoe UI",600)
      label(p[8],cx+22,top+99,14,"#cdc6d9")
      ctx.globalAlpha=1
      const glass=ctx.createLinearGradient(0,cy-34,0,cy+34)
      glass.addColorStop(0,"#ffffff29");glass.addColorStop(.54,"#ffffff06");glass.addColorStop(1,"#e7d3ff1c")
      pill(mid-181,cy-34,362,68,34,glass,"#ffffff60")
      const stretch=Math.sin(Math.PI*u), lw=88+14*stretch, lh=58-7*stretch
      const shine=ctx.createLinearGradient(0,cy-29,0,cy+29)
      shine.addColorStop(0,"#ffffff52");shine.addColorStop(.55,"#ffffff16");shine.addColorStop(1,"#bb85ff85")
      pill(mid-132+lens*88-lw/2,cy-lh/2,lw,lh,lh/2,shine,"#ffffff88")
      pages.forEach(([title,icon],i)=>{
        const color=active===i?"#ffffff":"#d3cae1"
        label(icon,mid-132+i*88,cy-9,i===active?22:20,color,"Segoe MDL2 Assets",400,true)
        label(title,mid-132+i*88,cy+15,12,color,"Segoe UI",400,true)
      })
    }
    function tick(now:number){
      if(document.hidden) return
      const step=Math.floor(now*30/1000)
      if(last!==step || now-changed<440){ draw(now);last=step }
      if(!ready) {ready=true; requestAnimationFrame(()=>window.__TAURI__?.core.invoke("ready"))}
      if(!motion.matches) frame=requestAnimationFrame(tick)
    }
    function refresh(){
      cancelAnimationFrame(frame)
      w=innerWidth;h=innerHeight
      el.width=Math.round(w*devicePixelRatio);el.height=Math.round(h*devicePixelRatio)
      ctx.setTransform(devicePixelRatio,0,0,devicePixelRatio,0,0)
      last=-1
      tick(performance.now())
    }
    window.switchTab=(i)=>{
      if(i===active) return
      from=lens;active=i;changed=performance.now();setActive(i)
      if(motion.matches) draw(changed)
    }
    function key(e:KeyboardEvent){
      if(e.key==="ArrowRight") window.switchTab((active+1)%4)
      if(e.key==="ArrowLeft") window.switchTab((active+3)%4)
      if(/^[1-4]$/.test(e.key)) window.switchTab(Number(e.key)-1)
    }
    window.addEventListener("resize",refresh)
    window.addEventListener("keydown",key)
    document.addEventListener("visibilitychange",refresh)
    motion.addEventListener("change",refresh)
    refresh()
    return ()=>{cancelAnimationFrame(frame);window.removeEventListener("resize",refresh)
      window.removeEventListener("keydown",key);document.removeEventListener("visibilitychange",refresh)
      motion.removeEventListener("change",refresh)}
  },[])
  return <><canvas ref={canvas} style={{position:"fixed",width:"100%",height:"100%"}}/>
    <nav aria-label="Main" style={{position:"fixed",bottom:34,left:"50%",transform:"translateX(-50%)"}}>
      {pages.map(([name],i)=><button key={name} aria-label={name} aria-pressed={active===i}
        onClick={()=>window.switchTab(i)} style={{width:88,height:58,border:0,borderRadius:32,background:"transparent",cursor:"pointer"}}/>)}
    </nav></>
}
createRoot(document.getElementById("root")!).render(<App/>)
