//! Private IPv4 transport. Only the window thread can commit an authenticated merge.
use crate::store::Study;
use phoenix_study::{token, Agenda, LIMIT};
use std::{
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream},
    os::windows::process::CommandExt,
    process::Command,
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{sync_channel, SyncSender},
        Mutex,
    },
    thread,
    time::{Duration, Instant},
};
use windows::Win32::{
    Foundation::{HWND, LPARAM, WPARAM},
    UI::WindowsAndMessaging::{PostMessageW, WM_APP},
};

pub const MESSAGE: u32 = WM_APP + 9;
const PORT: u16 = 47163;
static ENABLED: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<String> = Mutex::new(String::new());
static ADDRESS: Mutex<Option<Ipv4Addr>> = Mutex::new(None);
static WORKER: Mutex<Option<thread::Thread>> = Mutex::new(None);
struct Incoming {
    peer: String,
    challenge: String,
    material: bool,
    body: Vec<u8>,
    tx: SyncSender<Vec<u8>>,
}
static PENDING: Mutex<Option<Incoming>> = Mutex::new(None);

pub fn status() -> String {
    if !ENABLED.load(Ordering::Acquire) {
        return "Sync off".into();
    }
    STATUS.lock().unwrap().clone()
}
fn set(s: &str) {
    *STATUS.lock().unwrap() = s.to_string();
}
fn tail(ip: Ipv4Addr) -> bool {
    let b = ip.octets();
    b[0] == 100 && (64..128).contains(&b[1])
}
fn address() -> Option<Ipv4Addr> {
    let cli = std::path::PathBuf::from(std::env::var_os("ProgramFiles")?)
        .join("Tailscale")
        .join("tailscale.exe");
    let result = Command::new(cli)
        .args(["ip", "-4"])
        .creation_flags(0x08000000)
        .output()
        .ok()?;
    if !result.status.success() {
        return None;
    }
    let ip = std::str::from_utf8(&result.stdout)
        .ok()?
        .trim()
        .parse()
        .ok()?;
    tail(ip).then_some(ip)
}
pub fn enable(on: bool) {
    ENABLED.store(on, Ordering::Release);
    if !on {
        set("Sync off");
        let addr = *ADDRESS.lock().unwrap();
        if let Some(ip) = addr {
            let _ = TcpStream::connect_timeout(&(ip, PORT).into(), Duration::from_millis(100));
        }
    } else {
        set("Connecting to Tailscale…");
        if let Some(worker) = WORKER.lock().unwrap().as_ref() {
            worker.unpark();
        }
    }
}
pub fn start(hwnd: HWND, on: bool) {
    let raw = hwnd.0 as usize;
    enable(on);
    let task = thread::spawn(move || {
        let mut library = crate::materials::Library::default();
        loop {
            if !ENABLED.load(Ordering::Acquire) {
                thread::park();
                continue;
            }
            let Some(ip) = address() else {
                set("Waiting for Tailscale");
                thread::sleep(Duration::from_secs(8));
                continue;
            };
            let Ok(server) = TcpListener::bind((ip, PORT)) else {
                set("Cannot listen on Tailscale");
                thread::sleep(Duration::from_secs(8));
                continue;
            };
            *ADDRESS.lock().unwrap() = Some(ip);
            set(&format!("PC  {ip}"));
            while ENABLED.load(Ordering::Acquire) {
                let Ok((mut socket, peer)) = server.accept() else {
                    break;
                };
                if !ENABLED.load(Ordering::Acquire) {
                    break;
                }
                let IpAddr::V4(remote) = peer.ip() else {
                    continue;
                };
                if remote == ip {
                    break;
                }
                if !tail(remote) {
                    continue;
                }
                if exchange(raw, &mut socket, remote.to_string(), &mut library).is_some() {
                    set(&format!(
                        "PC  {ip}   ·   Synced {}",
                        chrono::Local::now().format("%H:%M")
                    ));
                }
            }
            *ADDRESS.lock().unwrap() = None;
        }
    });
    *WORKER.lock().unwrap() = Some(task.thread().clone());
}
fn exchange(
    raw: usize,
    s: &mut TcpStream,
    peer: String,
    library: &mut crate::materials::Library,
) -> Option<()> {
    s.set_read_timeout(Some(Duration::from_secs(5))).ok()?;
    s.set_write_timeout(Some(Duration::from_secs(5))).ok()?;
    let challenge = token();
    s.write_all(challenge.as_bytes()).ok()?;
    let mut header = [0; 4];
    s.read_exact(&mut header).ok()?;
    let size = u32::from_be_bytes(header);
    let material = size & 0x80000000 != 0;
    let v2 = material && size & 0x40000000 != 0;
    let len = (size & if v2 { 0x3fffffff } else { 0x7fffffff }) as usize;
    if material {
        if !(if v2 { 29..=10_000_102 } else { 33..=10_000_028 }).contains(&len) {
            return None;
        }
        let (tx, rx) = sync_channel(1);
        *PENDING.lock().unwrap() = Some(Incoming {
            peer,
            challenge: challenge.clone(),
            material,
            body: vec![],
            tx,
        });
        unsafe {
            PostMessageW(Some(HWND(raw as _)), MESSAGE, WPARAM(0), LPARAM(0)).ok()?;
        }
        let key = String::from_utf8(rx.recv_timeout(Duration::from_secs(5)).ok()?).ok()?;
        let mut body = vec![0; len];
        let start = Instant::now();
        for chunk in body.chunks_mut(65536) {
            if start.elapsed() > Duration::from_secs(45) || !ENABLED.load(Ordering::Acquire) {
                return None;
            }
            s.read_exact(chunk).ok()?;
        }
        if v2 {
            let request = phoenix_study::open_pdf_request(&body, &key, &challenge).ok()?;
            if !ENABLED.load(Ordering::Acquire) {
                return None;
            }
            let reply = library.reply(&request)?;
            let bytes = phoenix_study::seal_pdf_response(&reply, &key, &challenge, &body).ok()?;
            s.write_all(&(bytes.len() as u32).to_be_bytes()).ok()?;
            return s.write_all(&bytes).ok();
        }
        let mut info = [0; 41];
        s.read_exact(&mut info).ok()?;
        let subject = std::str::from_utf8(&info[..9]).ok()?;
        let id = std::str::from_utf8(&info[9..]).ok()?;
        if !crate::semester::COURSES.iter().any(|c| c.0 == subject)
            || !id.bytes().all(|x| x.is_ascii_hexdigit())
        {
            return None;
        }
        let auth = format!("{challenge}/{subject}/{id}");
        let pdf = phoenix_study::open_material(&body, &key, &auth).ok()?;
        let dir = crate::materials::directory(subject)?;
        let path = dir.join(format!("{id}.pdf"));
        if path.exists() {
            if std::fs::read(path).ok()? != pdf {
                return None;
            }
        } else {
            let temp = dir.join(format!("{}.part", token()));
            std::fs::write(&temp, &pdf).ok()?;
            std::fs::rename(temp, path).ok()?;
        }
        let mut aad = format!("PhoenixPDF/1/ok/{challenge}").into_bytes();
        aad.extend_from_slice(&body[..12]);
        let ack = Agenda::default().seal_for(&key, &aad).ok()?;
        s.write_all(&(ack.len() as u32).to_be_bytes()).ok()?;
        return s.write_all(&ack).ok();
    }
    if !(28..=LIMIT).contains(&len) {
        return None;
    }
    let mut body = vec![0; len];
    let start = Instant::now();
    let mut used = 0;
    while used < len {
        if start.elapsed() > Duration::from_secs(8) {
            return None;
        }
        let n = s.read(&mut body[used..]).ok()?;
        if n == 0 {
            return None;
        }
        used += n;
    }
    let (tx, rx) = sync_channel(1);
    *PENDING.lock().unwrap() = Some(Incoming {
        peer,
        challenge,
        material,
        body,
        tx,
    });
    unsafe {
        PostMessageW(Some(HWND(raw as _)), MESSAGE, WPARAM(0), LPARAM(0)).ok()?;
    }
    let result = rx.recv_timeout(Duration::from_secs(6)).ok();
    PENDING.lock().unwrap().take();
    let response = result?;
    s.write_all(&(response.len() as u32).to_be_bytes()).ok()?;
    s.write_all(&response).ok()
}
pub fn accept(study: &mut Study, editing: bool) -> bool {
    let Some(req) = PENDING.lock().unwrap().take() else {
        return false;
    };
    if editing || !study.online || (!study.phone.is_empty() && study.phone != req.peer) {
        return false;
    }
    if req.material {
        if !study.phone.is_empty() {
            let _ = req.tx.send(study.code.as_bytes().to_vec());
        }
        return false;
    }
    let mut aad = format!("PhoenixSync/1/push/{}", req.challenge);
    let Ok(other) = Agenda::open_for(&req.body, &study.code, aad.as_bytes()) else {
        return false;
    };
    let mut next = study.clone();
    let Ok(changes) = next.agenda.merge(other) else {
        return false;
    };
    aad = format!("PhoenixSync/1/pull/{}", req.challenge);
    let mut context = aad.into_bytes();
    context.extend_from_slice(&req.body[..12]);
    let Ok(response) = next.agenda.seal_for(&study.code, &context) else {
        return false;
    };
    let changed = changes > 0 || next.phone.is_empty();
    if changed {
        next.phone = req.peer;
        if next.save().is_err() {
            return false;
        }
        *study = next;
    }
    let _ = req.tx.send(response);
    changed
}
