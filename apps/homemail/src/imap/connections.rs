use std::{
    io::{self, Read, Write},
    net::{TcpListener, TcpStream},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc::{sync_channel, Receiver, SyncSender, TrySendError},
        Arc, Mutex,
    },
    time::{Duration, Instant},
};

/// A bounded set of TLS workers. A waiting client can borrow a slot held by
/// an idle cached connection. A command and its literal always finish first.
pub struct Connections {
    receiver: Mutex<Receiver<TcpStream>>,
    waiting: AtomicBool,
}
impl Connections {
    pub fn new() -> (Arc<Self>, SyncSender<TcpStream>) {
        let (tx, rx) = sync_channel(0);
        (
            Arc::new(Self {
                receiver: Mutex::new(rx),
                waiting: AtomicBool::new(false),
            }),
            tx,
        )
    }
    pub fn accept(&self, listener: TcpListener, sender: SyncSender<TcpStream>) {
        for socket in listener.incoming().flatten() {
            match sender.try_send(socket) {
                Ok(()) => (),
                Err(TrySendError::Disconnected(_)) => break,
                Err(TrySendError::Full(socket)) => {
                    self.waiting.store(true, Ordering::Release);
                    let sent = sender.send(socket);
                    self.waiting.store(false, Ordering::Release);
                    if sent.is_err() {
                        break;
                    }
                }
            }
        }
    }
    pub fn next(&self) -> Option<TcpStream> {
        self.receiver.lock().unwrap().recv().ok()
    }
}
pub(super) struct Input<'a, S> {
    pub stream: S,
    pub pool: Option<&'a Connections>,
    pub boundary: bool,
    pub idle: bool,
}
impl<S: Read> Read for Input<'_, S> {
    fn read(&mut self, b: &mut [u8]) -> io::Result<usize> {
        let start = Instant::now();
        loop {
            match self.stream.read(b) {
                Err(e)
                    if self.pool.is_some()
                        && matches!(
                            e.kind(),
                            io::ErrorKind::TimedOut | io::ErrorKind::WouldBlock
                        ) =>
                {
                    if self.idle {
                        let pool = self.pool.unwrap();
                        return Err(if pool.waiting.swap(false, Ordering::AcqRel) {
                            io::ErrorKind::TimedOut
                        } else {
                            io::ErrorKind::WouldBlock
                        }
                        .into());
                    }
                    if self.boundary {
                        if self.pool.unwrap().waiting.swap(false, Ordering::AcqRel)
                            || start.elapsed() >= Duration::from_secs(1800)
                        {
                            return Err(io::ErrorKind::TimedOut.into());
                        }
                    } else if start.elapsed() >= Duration::from_secs(45) {
                        return Err(e);
                    }
                }
                result => return result,
            }
        }
    }
}
impl<S: Write> Write for Input<'_, S> {
    fn write(&mut self, b: &[u8]) -> io::Result<usize> {
        self.stream.write(b)
    }
    fn flush(&mut self) -> io::Result<()> {
        self.stream.flush()
    }
}
