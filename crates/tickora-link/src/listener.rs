use std::net::{Ipv4Addr, Shutdown, SocketAddr, TcpListener, TcpStream};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::mpsc::{Receiver, Sender, SyncSender, channel, sync_channel};
use std::sync::{Arc, Mutex};
use std::thread;
use std::time::{Duration, Instant};

use tickora_project::Json;

use crate::VERSION;
use crate::client::Client;
use crate::file::LinkFile;
use crate::serve::Request;
use crate::wire::{LONGEST_LINE, Line, is_same, member, number, object, refused, too_busy};

pub const MOST_LINKS: usize = 8;
pub const FIRST_LINE_WITHIN: Duration = Duration::from_secs(2);
pub const TOO_LATE_AFTER: Duration = Duration::from_secs(8);
const LOOKS_EVERY: Duration = Duration::from_millis(25);

type Wake = Arc<dyn Fn() + Send + Sync>;

pub struct Asked {
    pub request: Request,
    at: Instant,
    settled: Arc<AtomicBool>,
    reply: SyncSender<Json>,
}

impl Asked {
    pub fn is_late(&self) -> bool {
        self.at.elapsed() > TOO_LATE_AFTER
    }

    pub fn answer(self, json: Json) {
        let _ = self.reply.send(json);
    }
}

struct Common {
    secret: String,
    stop: AtomicBool,
    links: AtomicUsize,
    open: AtomicUsize,
    streams: Mutex<Vec<(usize, TcpStream)>>,
    met: AtomicUsize,
    wake: Wake,
}

pub struct Listener {
    root: PathBuf,
    file: LinkFile,
    asked: Receiver<Asked>,
    common: Arc<Common>,
}

pub enum Opened {
    Listening(Listener),
    Taken,
}

impl Listener {
    pub fn open(root: &Path, wake: impl Fn() + Send + Sync + 'static) -> Result<Opened, String> {
        if Client::is_alive(root) {
            return Ok(Opened::Taken);
        }
        let home = SocketAddr::from((Ipv4Addr::LOCALHOST, 0));
        let failed = |error: std::io::Error| format!("the link cannot listen: {error}");
        let listener = TcpListener::bind(home).map_err(failed)?;
        listener.set_nonblocking(true).map_err(failed)?;
        let file = LinkFile::new(listener.local_addr().map_err(failed)?.port())?;
        file.write(root)?;
        let common = Arc::new(Common {
            secret: file.secret.clone(),
            stop: AtomicBool::new(false),
            links: AtomicUsize::new(0),
            open: AtomicUsize::new(0),
            streams: Mutex::new(Vec::new()),
            met: AtomicUsize::new(0),
            wake: Arc::new(wake),
        });
        let (tell, asked) = channel();
        let shared = common.clone();
        thread::spawn(move || accept(&listener, &shared, &tell));
        Ok(Opened::Listening(Listener {
            root: root.to_path_buf(),
            file,
            asked,
            common,
        }))
    }

    pub fn take(&self) -> Option<Asked> {
        loop {
            let asked = self.asked.try_recv().ok()?;
            if asked.settled.swap(true, Ordering::SeqCst) {
                continue;
            }
            if asked.is_late() {
                asked.answer(too_busy());
            } else {
                return Some(asked);
            }
        }
    }

    pub fn links(&self) -> usize {
        self.common.links.load(Ordering::SeqCst)
    }

    pub fn port(&self) -> u16 {
        self.file.port
    }
}

impl Drop for Listener {
    fn drop(&mut self) {
        self.common.stop.store(true, Ordering::SeqCst);
        if let Ok(streams) = self.common.streams.lock() {
            for (_, stream) in streams.iter() {
                let _ = stream.shutdown(Shutdown::Both);
            }
        }
        self.file.remove(&self.root);
    }
}

fn accept(listener: &TcpListener, common: &Arc<Common>, tell: &Sender<Asked>) {
    while !common.stop.load(Ordering::SeqCst) {
        let Ok((stream, _)) = listener.accept() else {
            thread::sleep(LOOKS_EVERY);
            continue;
        };
        if common.open.load(Ordering::SeqCst) >= MOST_LINKS {
            continue;
        }
        common.open.fetch_add(1, Ordering::SeqCst);
        let (common, tell) = (common.clone(), tell.clone());
        thread::spawn(move || {
            let _ = serve(&stream, &common, &tell);
            let _ = stream.shutdown(Shutdown::Both);
            common.open.fetch_sub(1, Ordering::SeqCst);
            (common.wake)();
        });
    }
}

fn greeted(line: &mut Line, common: &Common) -> bool {
    let Ok(Some(hello)) = line.read_first(FIRST_LINE_WITHIN) else {
        return false;
    };
    let version = member(&hello, "tickora_link").and_then(number);
    let secret = member(&hello, "secret").and_then(Json::text);
    let known = secret.is_some_and(|secret| is_same(secret, &common.secret));
    if !known {
        return false;
    }
    if version != Some(VERSION) {
        let why = format!("this editor speaks version {VERSION} of the link");
        let _ = line.write(&refused(&why));
        return false;
    }
    true
}

fn serve(stream: &TcpStream, common: &Arc<Common>, tell: &Sender<Asked>) -> std::io::Result<()> {
    stream.set_nonblocking(false)?;
    stream.set_nodelay(true)?;
    let mut line = Line::on(stream)?;
    if !greeted(&mut line, common) {
        return Ok(());
    }
    line.stream().set_read_timeout(None)?;
    let number = common.met.fetch_add(1, Ordering::SeqCst);
    if let Ok(mut streams) = common.streams.lock() {
        streams.push((number, stream.try_clone()?));
    }
    common.links.fetch_add(1, Ordering::SeqCst);
    (common.wake)();
    let welcome = object(vec![("ok", Json::Flag(true))]);
    let welcomed = line.write(&welcome);
    let served = welcomed.and_then(|()| talk(&mut line, common, tell));
    common.links.fetch_sub(1, Ordering::SeqCst);
    if let Ok(mut streams) = common.streams.lock() {
        streams.retain(|(known, _)| *known != number);
    }
    served
}

fn talk(line: &mut Line, common: &Common, tell: &Sender<Asked>) -> std::io::Result<()> {
    while !common.stop.load(Ordering::SeqCst) {
        let json = match line.read(LONGEST_LINE) {
            Ok(Some(json)) => json,
            Ok(None) => break,
            Err(reason) => {
                line.write(&refused(&reason))?;
                break;
            }
        };
        let request = match Request::read(&json) {
            Ok(request) => request,
            Err(reason) => {
                line.write(&refused(&reason))?;
                continue;
            }
        };
        let (reply, answered) = sync_channel(1);
        let settled = Arc::new(AtomicBool::new(false));
        let asked = Asked {
            request,
            at: Instant::now(),
            settled: settled.clone(),
            reply,
        };
        if tell.send(asked).is_err() {
            break;
        }
        (common.wake)();
        let waits = TOO_LATE_AFTER + Duration::from_secs(1);
        let answer = match answered.recv_timeout(waits) {
            Ok(answer) => answer,
            Err(_) if !settled.swap(true, Ordering::SeqCst) => too_busy(),
            Err(_) => match answered.recv() {
                Ok(answer) => answer,
                Err(_) => break,
            },
        };
        line.write(&answer)?;
    }
    Ok(())
}
