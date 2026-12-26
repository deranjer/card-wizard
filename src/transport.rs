//! Local transport shared by the GUI and the stdio MCP process.
use serde::{Deserialize, Serialize};
use serde_json::Value;
use std::{
    fs,
    io::{self, Read, Write},
    net::{Ipv4Addr, TcpListener, TcpStream},
    path::PathBuf,
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
        mpsc,
    },
    thread,
    time::{Duration, Instant},
};

pub const MAX: usize = 1024 * 1024;
const TIMEOUT: Duration = Duration::from_secs(50);
const OFFLINE: &str =
    "No live project. In Card Wizard Studio, choose File > Enable MCP live editing.";
pub type Reply = Result<Value, String>;
#[derive(Serialize, Deserialize)]
pub struct Call {
    pub name: String,
    pub arguments: Value,
}
#[derive(Serialize, Deserialize)]
struct Endpoint {
    port: u16,
    token: [u8; 32],
}
pub(crate) fn home() -> io::Result<PathBuf> {
    let base = std::env::var_os("LOCALAPPDATA")
        .or_else(|| std::env::var_os("XDG_RUNTIME_DIR"))
        .or_else(|| std::env::var_os("HOME"))
        .ok_or_else(|| io::Error::other("User profile unavailable"))?;
    Ok(PathBuf::from(base).join("CardWizardStudio").join("Live"))
}

fn send(stream: &mut TcpStream, value: &impl Serialize) -> io::Result<()> {
    let buf = serde_json::to_vec(value)?;
    stream.write_all(&(buf.len() as u32).to_be_bytes())?;
    stream.write_all(&buf)
}
fn receive<T: serde::de::DeserializeOwned>(stream: &mut TcpStream, limit: usize) -> io::Result<T> {
    let mut len = [0; 4];
    stream.read_exact(&mut len)?;
    let n = u32::from_be_bytes(len) as usize;
    if n > limit {
        return Err(io::Error::other("Message too large"));
    }
    let mut buf = vec![0; n];
    stream.read_exact(&mut buf)?;
    Ok(serde_json::from_slice(&buf)?)
}
fn deadlines(stream: &TcpStream) -> io::Result<()> {
    stream.set_read_timeout(Some(TIMEOUT + Duration::from_secs(2)))?;
    stream.set_write_timeout(Some(TIMEOUT))
}
pub fn call_live(call: Call) -> Reply {
    let path = home().map_err(|e| e.to_string())?;
    request(path, call)
}
fn request(dir: PathBuf, call: Call) -> Reply {
    let endpoint: Endpoint = fs::read(dir.join("session.json"))
        .ok()
        .and_then(|b| serde_json::from_slice(&b).ok())
        .ok_or(OFFLINE)?;
    let mut stream = TcpStream::connect_timeout(
        &(Ipv4Addr::LOCALHOST, endpoint.port).into(),
        Duration::from_secs(2),
    )
    .map_err(|_| OFFLINE)?;
    deadlines(&stream).map_err(|e| e.to_string())?;
    stream.write_all(&endpoint.token).map_err(|_| OFFLINE)?;
    send(&mut stream, &call).map_err(|e| e.to_string())?;
    receive(&mut stream, 16 * MAX)
        .map_err(|_| "Connection interrupted. Read the project again before retrying.".to_owned())?
}

struct Pending {
    call: Call,
    due: Instant,
    reply: mpsc::Sender<Reply>,
}
pub struct Link {
    receiver: mpsc::Receiver<Pending>,
    running: Arc<AtomicBool>,
    file: PathBuf,
    _lock: fs::File,
    session: u64,
    revision: u64,
}
impl Drop for Link {
    fn drop(&mut self) {
        self.running.store(false, Ordering::Release);
        let _ = fs::remove_file(&self.file);
    }
}
impl Link {
    pub fn start(wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        Self::bind(home()?, wake)
    }
    fn bind(dir: PathBuf, wake: impl Fn() + Send + 'static) -> io::Result<Self> {
        fs::create_dir_all(&dir)?;
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
        }
        let lock = fs::File::options()
            .create(true)
            .truncate(false)
            .read(true)
            .write(true)
            .open(dir.join("owner.lock"))?;
        lock.try_lock().map_err(|_| {
            io::Error::other("Another Studio window already has live editing enabled")
        })?;
        let listener = TcpListener::bind((Ipv4Addr::LOCALHOST, 0))?;
        listener.set_nonblocking(true)?;
        let mut token = [0u8; 32];
        getrandom::fill(&mut token).map_err(|e| io::Error::other(e.to_string()))?;
        let session = getrandom::u64().map_err(|e| io::Error::other(e.to_string()))?;
        let file = dir.join("session.json");
        fs::write(
            &file,
            serde_json::to_vec(&Endpoint {
                port: listener.local_addr()?.port(),
                token,
            })?,
        )?;
        let (tx, receiver) = mpsc::channel();
        let running = Arc::new(AtomicBool::new(true));
        let active = running.clone();
        thread::Builder::new()
            .name("studio-live".into())
            .spawn(move || {
                while active.load(Ordering::Acquire) {
                    match listener.accept() {
                        Ok((mut stream, _)) => {
                            let _ = stream.set_nonblocking(false);
                            let mut key = [0; 32];
                            if deadlines(&stream).is_err()
                                || stream.read_exact(&mut key).is_err()
                                || key != token
                            {
                                continue;
                            }
                            let Ok(call) = receive(&mut stream, MAX) else {
                                continue;
                            };
                            let (reply, result) = mpsc::channel();
                            if tx
                                .send(Pending {
                                    call,
                                    due: Instant::now() + Duration::from_secs(5),
                                    reply,
                                })
                                .is_err()
                            {
                                break;
                            }
                            wake();
                            let answer = result.recv_timeout(TIMEOUT).unwrap_or_else(|_| {
                                Err("Studio timed out. Refresh the project before retrying.".into())
                            });
                            let _ = send(&mut stream, &answer);
                        }
                        Err(_) => thread::sleep(Duration::from_millis(30)),
                    }
                }
            })?;
        Ok(Self {
            receiver,
            running,
            file,
            _lock: lock,
            session,
            revision: 0,
        })
    }
    pub fn revision(&self) -> String {
        format!("{:016x}-{}", self.session, self.revision)
    }
    pub fn changed(&mut self) {
        self.revision += 1;
    }
    pub fn poll(&mut self, handle: impl FnOnce(Call, &mut Self, mpsc::Sender<Reply>)) {
        if let Ok(job) = self.receiver.try_recv()
            && Instant::now() < job.due
        {
            handle(job.call, self, job.reply);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn link_is_exclusive_and_disconnects() {
        let path = std::env::temp_dir().join(format!("cw-live-{}", getrandom::u64().unwrap()));
        let (tx, rx) = mpsc::channel();
        let mut live = Link::bind(path.clone(), move || tx.send(()).unwrap()).unwrap();
        assert!(Link::bind(path.clone(), || {}).is_err());
        let dir = path.clone();
        let client = thread::spawn(move || {
            request(
                dir,
                Call {
                    name: "get_project".into(),
                    arguments: serde_json::json!({}),
                },
            )
        });
        rx.recv_timeout(TIMEOUT).unwrap();
        live.poll(|call, _, tx| tx.send(Ok(Value::String(call.name))).unwrap());
        assert_eq!(client.join().unwrap().unwrap(), "get_project");
        let mut studio = crate::Studio::new();
        studio.live = Some(live);
        studio.swap_project(crate::Studio::new());
        assert!(studio.live.is_none());
        assert!(!path.join("session.json").exists());
        fs::remove_file(path.join("owner.lock")).unwrap();
        fs::remove_dir(path).unwrap();
    }
}
