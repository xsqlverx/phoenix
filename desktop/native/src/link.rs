//! Private IPv4 transport. Only the window thread can commit an authenticated merge.
use crate::store::Study;
use phoenix_study::{token, Agenda, DataResult, LIMIT};
use std::{
    collections::VecDeque,
    io::{Read, Write},
    net::{IpAddr, Ipv4Addr, TcpListener, TcpStream},
    os::windows::process::CommandExt,
    process::Command,
    sync::{
        atomic::{AtomicBool, AtomicUsize, Ordering},
        mpsc::{sync_channel, SyncSender},
        Arc, Mutex,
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
const MAX_PENDING: usize = 16;
const MAX_WORKERS: usize = 4;

static ENABLED: AtomicBool = AtomicBool::new(false);
static STATUS: Mutex<String> = Mutex::new(String::new());
static ADDRESS: Mutex<Option<Ipv4Addr>> = Mutex::new(None);
static WORKER: Mutex<Option<thread::Thread>> = Mutex::new(None);

struct Incoming {
    id: u64,
    peer: String,
    challenge: String,
    material: bool,
    body: Vec<u8>,
    tx: SyncSender<Vec<u8>>,
}

#[derive(Default)]
struct PendingQueue {
    next_id: u64,
    items: VecDeque<Incoming>,
}

impl PendingQueue {
    const fn new() -> Self {
        Self {
            next_id: 0,
            items: VecDeque::new(),
        }
    }

    fn push(&mut self, mut req: Incoming) -> Option<u64> {
        if self.items.len() >= MAX_PENDING {
            return None;
        }
        self.next_id = self.next_id.wrapping_add(1);
        req.id = self.next_id;
        let id = req.id;
        self.items.push_back(req);
        Some(id)
    }

    fn remove(&mut self, id: u64) -> Option<Incoming> {
        let pos = self.items.iter().position(|r| r.id == id)?;
        self.items.remove(pos)
    }

    fn pop(&mut self) -> Option<Incoming> {
        self.items.pop_front()
    }
}

static PENDING: Mutex<PendingQueue> = Mutex::new(PendingQueue::new());

struct WorkerGuard(Arc<AtomicUsize>);
impl Drop for WorkerGuard {
    fn drop(&mut self) {
        self.0.fetch_sub(1, Ordering::AcqRel);
    }
}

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
        let library = Arc::new(Mutex::new(crate::materials::Library::default()));
        let active_workers = Arc::new(AtomicUsize::new(0));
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
                let acquired = active_workers
                    .fetch_update(Ordering::AcqRel, Ordering::Acquire, |n| {
                        (n < MAX_WORKERS).then_some(n + 1)
                    })
                    .is_ok();
                if !acquired {
                    continue;
                }
                let lib = Arc::clone(&library);
                let workers = Arc::clone(&active_workers);
                thread::spawn(move || {
                    let _guard = WorkerGuard(workers);
                    if exchange(raw, &mut socket, remote.to_string(), &lib).is_some() {
                        set(&format!(
                            "PC  {ip}   ·   Synced {}",
                            chrono::Local::now().format("%H:%M")
                        ));
                    }
                });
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
    library: &Mutex<crate::materials::Library>,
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
        if !(if v2 { 29..=phoenix_study::PDF_REQUEST_MAX } else { 33..=10_000_028 }).contains(&len) {
            return None;
        }
        let (tx, rx) = sync_channel(1);
        let id = PENDING.lock().unwrap().push(Incoming {
            id: 0,
            peer,
            challenge: challenge.clone(),
            material,
            body: vec![],
            tx,
        })?;
        if unsafe { PostMessageW(Some(HWND(raw as _)), MESSAGE, WPARAM(0), LPARAM(0)).is_err() } {
            PENDING.lock().unwrap().remove(id);
            return None;
        }
        let key_bytes = match rx.recv_timeout(Duration::from_secs(5)) {
            Ok(bytes) => bytes,
            Err(_) => {
                PENDING.lock().unwrap().remove(id);
                return None;
            }
        };
        let key = String::from_utf8(key_bytes).ok()?;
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
            let reply = library.lock().unwrap().reply(&request)?;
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
    let id = PENDING.lock().unwrap().push(Incoming {
        id: 0,
        peer,
        challenge,
        material,
        body,
        tx,
    })?;
    if unsafe { PostMessageW(Some(HWND(raw as _)), MESSAGE, WPARAM(0), LPARAM(0)).is_err() } {
        PENDING.lock().unwrap().remove(id);
        return None;
    }
    let response = match rx.recv_timeout(Duration::from_secs(6)) {
        Ok(bytes) => bytes,
        Err(_) => {
            PENDING.lock().unwrap().remove(id);
            return None;
        }
    };
    s.write_all(&(response.len() as u32).to_be_bytes()).ok()?;
    s.write_all(&response).ok()
}

fn process_request(
    req: Incoming,
    study: &mut Study,
    editing: bool,
    persist: &mut impl FnMut(&Study) -> DataResult<()>,
) -> bool {
    if editing || !study.online {
        return false;
    }
    if req.material {
        if !study.phone.is_empty() && study.phone == req.peer {
            let _ = req.tx.send(study.code.as_bytes().to_vec());
        }
        return false;
    }
    let Some(nonce) = req.body.get(..12) else {
        return false;
    };
    let mut aad = format!("PhoenixSync/1/push/{}", req.challenge);
    let Ok(other) = Agenda::open_for(&req.body, &study.code, aad.as_bytes()) else {
        return false;
    };
    let mut next = study.clone();
    let Ok(changes) = next.merge_phone(other) else {
        return false;
    };
    aad = format!("PhoenixSync/1/pull/{}", req.challenge);
    let mut context = aad.into_bytes();
    context.extend_from_slice(nonce);
    let Ok(response) = next.agenda.seal_for(&study.code, &context) else {
        return false;
    };
    // Key-bound pairing: any Tailscale peer that proves knowledge of `study.code`
    // against the fresh challenge can sync and refresh the remembered phone IPv4.
    let changed = changes > 0 || next.phone != req.peer;
    if changed {
        next.phone = req.peer;
        if persist(&next).is_err() {
            return false;
        }
        *study = next;
    }
    let _ = req.tx.send(response);
    changed
}

fn accept_queue(
    queue: &Mutex<PendingQueue>,
    study: &mut Study,
    editing: bool,
    mut persist: impl FnMut(&Study) -> DataResult<()>,
) -> bool {
    let mut any_changed = false;
    for _ in 0..MAX_PENDING {
        let req = { queue.lock().unwrap().pop() };
        let Some(req) = req else {
            break;
        };
        if process_request(req, study, editing, &mut persist) {
            any_changed = true;
        }
    }
    any_changed
}

pub fn accept(study: &mut Study, editing: bool) -> bool {
    accept_queue(&PENDING, study, editing, Study::save)
}

#[cfg(test)]
mod tests {
    use super::*;
    use phoenix_study::Entry;

    fn make_sync_request(
        peer: &str,
        challenge: &str,
        code: &str,
        agenda: &Agenda,
    ) -> (Incoming, std::sync::mpsc::Receiver<Vec<u8>>) {
        let (tx, rx) = sync_channel(1);
        let body = agenda
            .seal_for(code, format!("PhoenixSync/1/push/{challenge}").as_bytes())
            .unwrap();
        (
            Incoming {
                id: 0,
                peer: peer.to_string(),
                challenge: challenge.to_string(),
                material: false,
                body,
                tx,
            },
            rx,
        )
    }

    #[test]
    fn queue_handles_concurrent_sync_and_material_requests_without_dropping() {
        let queue = Mutex::new(PendingQueue::new());
        let mut study = Study::default();
        study.online = true;

        let c1 = token();
        let mut a1 = Agenda::default();
        a1.entries
            .push(Entry::new("Phone Task 1", "2026-12-28", "09:00").unwrap());
        let (req1, rx1) = make_sync_request("100.64.0.2", &c1, &study.code, &a1);
        let nonce1 = req1.body[..12].to_vec();

        let (mat_tx, mat_rx) = sync_channel(1);
        let mat_req = Incoming {
            id: 0,
            peer: "100.64.0.2".to_string(),
            challenge: token(),
            material: true,
            body: vec![],
            tx: mat_tx,
        };

        let c2 = token();
        let mut a2 = Agenda::default();
        a2.entries
            .push(Entry::new("Phone Task 2", "2026-12-28", "11:00").unwrap());
        let (req2, rx2) = make_sync_request("100.64.0.2", &c2, &study.code, &a2);
        let nonce2 = req2.body[..12].to_vec();

        {
            let mut q = queue.lock().unwrap();
            assert!(q.push(req1).is_some());
            assert!(q.push(mat_req).is_some());
            assert!(q.push(req2).is_some());
        }

        assert!(accept_queue(&queue, &mut study, false, |_| Ok(())));
        assert_eq!(study.phone, "100.64.0.2");
        assert_eq!(study.agenda.entries.len(), 2);

        let resp1 = rx1.try_recv().unwrap();
        let mut pull_aad1 = format!("PhoenixSync/1/pull/{c1}").into_bytes();
        pull_aad1.extend_from_slice(&nonce1);
        assert_eq!(Agenda::open_for(&resp1, &study.code, &pull_aad1).unwrap().entries.len(), 1);

        let key = String::from_utf8(mat_rx.try_recv().unwrap()).unwrap();
        assert_eq!(key, study.code);
        let resp2 = rx2.try_recv().unwrap();
        let mut pull_aad2 = format!("PhoenixSync/1/pull/{c2}").into_bytes();
        pull_aad2.extend_from_slice(&nonce2);
        assert_eq!(Agenda::open_for(&resp2, &study.code, &pull_aad2).unwrap().entries.len(), 2);
    }

    #[test]
    fn queue_is_bounded_and_timeout_removes_only_target_request() {
        let queue = Mutex::new(PendingQueue::new());
        let study = Study::default();
        let mut ids = Vec::new();
        {
            let mut q = queue.lock().unwrap();
            for i in 0..MAX_PENDING {
                let (req, _) = make_sync_request(
                    &format!("100.64.0.{}", i + 10),
                    &token(),
                    &study.code,
                    &Agenda::default(),
                );
                ids.push(q.push(req).unwrap());
            }
            let (overflow, _) =
                make_sync_request("100.64.0.99", &token(), &study.code, &Agenda::default());
            assert!(q.push(overflow).is_none());
            assert!(q.remove(ids[5]).is_some());
            assert!(q.remove(ids[5]).is_none());
            assert_eq!(q.items.len(), MAX_PENDING - 1);
        }
    }

    #[test]
    fn challenge_binding_replay_and_peer_checks_reject_invalid_requests() {
        let queue = Mutex::new(PendingQueue::new());
        let mut study = Study::default();
        study.online = true;
        study.phone = "100.64.0.2".into();

        // Challenge mismatch / replay fails AAD verification.
        let sealed_challenge = token();
        let server_challenge = token();
        let mut incoming_agenda = Agenda::default();
        incoming_agenda
            .entries
            .push(Entry::new("Replay", "2026-12-28", "10:00").unwrap());
        let (mut bad_challenge_req, rx_bad) =
            make_sync_request("100.64.0.2", &sealed_challenge, &study.code, &incoming_agenda);
        let expected_nonce = bad_challenge_req.body[..12].to_vec();
        bad_challenge_req.challenge = server_challenge;

        // Wrong key from another IP rejected.
        let good_challenge = token();
        let (wrong_key_req, rx_wrong) =
            make_sync_request("100.64.0.9", &good_challenge, &token(), &incoming_agenda);

        {
            let mut q = queue.lock().unwrap();
            q.push(bad_challenge_req).unwrap();
            q.push(wrong_key_req).unwrap();
        }
        assert!(!accept_queue(&queue, &mut study, false, |_| Ok(())));
        assert!(study.agenda.entries.is_empty());
        assert_eq!(study.phone, "100.64.0.2");
        assert!(rx_bad.try_recv().is_err());
        assert!(rx_wrong.try_recv().is_err());

        // Valid request while editing is rejected without mutating study.
        let valid_challenge = token();
        let (valid_req, rx_edit) =
            make_sync_request("100.64.0.2", &valid_challenge, &study.code, &incoming_agenda);
        let valid_nonce = valid_req.body[..12].to_vec();
        queue.lock().unwrap().push(valid_req).unwrap();
        assert!(!accept_queue(&queue, &mut study, true, |_| Ok(())));
        assert!(study.agenda.entries.is_empty());
        assert!(rx_edit.try_recv().is_err());

        // Valid request from a reassigned Tailscale IP succeeds and updates study.phone.
        let (valid_req2, rx_ok) =
            make_sync_request("100.64.0.9", &valid_challenge, &study.code, &incoming_agenda);
        let valid_nonce2 = valid_req2.body[..12].to_vec();
        assert_ne!(expected_nonce, valid_nonce);
        queue.lock().unwrap().push(valid_req2).unwrap();
        assert!(accept_queue(&queue, &mut study, false, |_| Ok(())));
        assert_eq!(study.phone, "100.64.0.9");
        let resp = rx_ok.try_recv().unwrap();
        let mut pull_aad = format!("PhoenixSync/1/pull/{valid_challenge}").into_bytes();
        pull_aad.extend_from_slice(&valid_nonce2);
        let pulled = Agenda::open_for(&resp, &study.code, &pull_aad).unwrap();
        assert_eq!(pulled.entries.len(), 1);
    }
}
