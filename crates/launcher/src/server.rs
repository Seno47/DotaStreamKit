//! Owns the server child and asynchronously reports its log output and HTTP readiness.
use std::{
    env, fs,
    io::{self, BufRead, BufReader, Read, Write},
    net::{Ipv4Addr, SocketAddr, TcpStream},
    os::windows::process::CommandExt,
    path::{Path, PathBuf},
    process::{Child, Command, Stdio},
    sync::{
        Arc,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::{Duration, Instant},
};

pub enum Message {
    Log(String),
    Ready,
    Slow,
}

fn data_dir(root: &Path) -> Option<PathBuf> {
    if let Some(path) = env::var_os("DOTASTREAMKIT_DATA_DIR").filter(|p| !p.is_empty()) {
        return Some(path.into());
    }
    let full = root.to_string_lossy().to_lowercase();
    let protected = ["ProgramFiles", "ProgramFiles(x86)"]
        .into_iter()
        .filter_map(env::var_os)
        .any(|p| Path::new(&full).starts_with(p.to_string_lossy().to_lowercase()));
    if !protected && !root.join("unins000.exe").is_file() {
        return None;
    }
    env::var_os("APPDATA").map(|p| Path::new(&p).join("DotaStreamKit"))
}

fn read_log<R: Read + Send + 'static>(pipe: R, deliver: impl Fn(Message) + Send + 'static) {
    thread::spawn(move || {
        let mut input = BufReader::new(pipe);
        let mut bytes = Vec::new();
        while input.read_until(b'\n', &mut bytes).is_ok_and(|n| n > 0) {
            deliver(Message::Log(
                String::from_utf8_lossy(&bytes)
                    .trim_end_matches(['\r', '\n'])
                    .to_owned(),
            ));
            bytes.clear();
        }
    });
}

fn ready(port: u16) -> bool {
    let address = SocketAddr::from((Ipv4Addr::LOCALHOST, port));
    let timeout = Duration::from_millis(750);
    let Ok(mut stream) = TcpStream::connect_timeout(&address, timeout) else {
        return false;
    };
    let _ = stream.set_read_timeout(Some(timeout));
    let _ = stream.set_write_timeout(Some(timeout));
    if write!(
        stream,
        "GET /api/state HTTP/1.1\r\nHost: 127.0.0.1:{port}\r\nConnection: close\r\n\r\n"
    )
    .is_err()
    {
        return false;
    }
    let mut status = String::new();
    BufReader::new(stream)
        .take(2048)
        .read_line(&mut status)
        .is_ok()
        && status.split_whitespace().nth(1).is_some_and(|s| s == "200")
}

pub struct Server {
    child: Child,
    stop: Arc<AtomicBool>,
}
impl Server {
    pub fn start(
        root: &Path,
        port: u16,
        deliver: impl Fn(Message) + Send + Clone + 'static,
    ) -> io::Result<Self> {
        let app = root.join("app");
        let server = root.join("runtime/dota-server.exe");
        fs::metadata(&server)?;
        let mut command = Command::new(server);
        command
            .env("DOTASTREAMKIT_APP_ROOT", &app)
            .current_dir(&app)
            .env("DOTASTREAMKIT_LAUNCHER", "1")
            .env("DOTASTREAMKIT_LAUNCHER_PID", std::process::id().to_string())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .stdin(Stdio::null())
            .creation_flags(0x08000000);
        let path = data_dir(root).unwrap_or_else(|| app.join("data"));
        deliver(Message::Log(format!("Data: {}", path.display())));
        command.env("DOTASTREAMKIT_DATA_DIR", path);
        let mut child = command.spawn()?;
        if let Some(stdout) = child.stdout.take() {
            read_log(stdout, deliver.clone());
        }
        if let Some(stderr) = child.stderr.take() {
            read_log(stderr, deliver.clone());
        }
        let stop = Arc::new(AtomicBool::new(false));
        let done = stop.clone();
        thread::spawn(move || {
            let start = Instant::now();
            let mut slow = false;
            while !done.load(Ordering::Acquire) {
                if ready(port) {
                    deliver(Message::Ready);
                    break;
                }
                if !slow && start.elapsed() > Duration::from_secs(15) {
                    deliver(Message::Slow);
                    slow = true;
                }
                thread::sleep(Duration::from_millis(500));
            }
        });
        Ok(Self { child, stop })
    }
    pub fn exit(&mut self) -> Option<u8> {
        self.child
            .try_wait()
            .ok()
            .flatten()
            .map(|s| s.code().and_then(|n| u8::try_from(n).ok()).unwrap_or(1))
    }
}
impl Drop for Server {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Release);
        if self.child.try_wait().is_ok_and(|s| s.is_none()) {
            let _ = self.child.kill();
            let _ = self.child.wait();
        }
    }
}
