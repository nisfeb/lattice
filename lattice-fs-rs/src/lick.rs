//! LickTransport: the lick (unix-socket IPC) transport. Same request shape as
//! Eyre (`[verb path query body]` in, `[status body]` out) but over the
//! grubbery lick port instead of HTTP. Auth is filesystem-presence. The socket
//! lives in the pier, so reaching it IS authorization (no cookie, no +code).
//!
//! Wire format (verified against vere 4.5, per gub/man/lick-echo): each frame,
//! both directions, is `0x00` + 4-byte LE length + `jam([mark noun])`.

use std::collections::HashMap;
use std::io::{Read, Write};
use std::net::Shutdown;
use std::os::unix::net::UnixStream;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Mutex;
use std::time::{Duration, Instant};

use crate::transport::{TErr, Transport, MAX_BODY};

// ---------- nouns ----------

#[derive(Clone, Debug, PartialEq)]
pub enum Noun {
    Atom(Vec<u8>), // little-endian, trailing zero bytes trimmed
    Cell(Box<Noun>, Box<Noun>),
}

pub fn cord(s: &str) -> Noun {
    Noun::Atom(trim(s.as_bytes().to_vec()))
}

pub fn cell(h: Noun, t: Noun) -> Noun {
    Noun::Cell(Box::new(h), Box::new(t))
}

impl Noun {
    pub fn as_string(&self) -> String {
        match self {
            Noun::Atom(a) => String::from_utf8_lossy(a).into_owned(),
            _ => String::new(),
        }
    }
    pub fn as_u64(&self) -> u64 {
        match self {
            Noun::Atom(a) => {
                let mut b = [0u8; 8];
                for (i, x) in a.iter().take(8).enumerate() {
                    b[i] = *x;
                }
                u64::from_le_bytes(b)
            }
            _ => 0,
        }
    }
    /// Cell accessors for the fixed reply shape `[status body]`.
    pub fn head(&self) -> Option<&Noun> {
        match self {
            Noun::Cell(h, _) => Some(h),
            _ => None,
        }
    }
    pub fn tail(&self) -> Option<&Noun> {
        match self {
            Noun::Cell(_, t) => Some(t),
            _ => None,
        }
    }
}

fn trim(mut v: Vec<u8>) -> Vec<u8> {
    while v.last() == Some(&0) {
        v.pop();
    }
    v
}

fn bit_len(a: &[u8]) -> usize {
    for i in (0..a.len()).rev() {
        if a[i] != 0 {
            return i * 8 + (8 - a[i].leading_zeros() as usize);
        }
    }
    0
}

// ---------- jam ----------

struct BitWriter {
    buf: Vec<u8>,
    nbits: usize,
}

impl BitWriter {
    fn new() -> Self {
        BitWriter { buf: Vec::new(), nbits: 0 }
    }
    fn bit(&mut self, b: u8) {
        let byte = self.nbits / 8;
        if byte >= self.buf.len() {
            self.buf.push(0);
        }
        if b & 1 == 1 {
            self.buf[byte] |= 1 << (self.nbits % 8);
        }
        self.nbits += 1;
    }
    fn bits(&mut self, val: u64, n: usize) {
        for i in 0..n {
            self.bit(((val >> i) & 1) as u8);
        }
    }
    fn atom_bits(&mut self, a: &[u8], n: usize) {
        for i in 0..n {
            let byte = i / 8;
            let b = if byte < a.len() { (a[byte] >> (i % 8)) & 1 } else { 0 };
            self.bit(b);
        }
    }
}

fn mat(w: &mut BitWriter, a: &[u8]) {
    let b = bit_len(a);
    if b == 0 {
        w.bit(1);
        return;
    }
    let c = 64 - (b as u64).leading_zeros() as usize; // b.bit_length()
    w.bits(1u64 << c, c + 1);
    w.bits((b as u64) & ((1u64 << (c - 1)) - 1), c - 1);
    w.atom_bits(a, b);
}

/// jam a noun. No backreference compression on write (valid, just non-optimal,
/// and the nexus cue handles it). cue below decodes backrefs the nexus may emit.
pub fn jam(n: &Noun) -> Vec<u8> {
    let mut w = BitWriter::new();
    jam_into(&mut w, n);
    if w.buf.is_empty() {
        w.buf.push(0);
    }
    w.buf
}

fn jam_into(w: &mut BitWriter, n: &Noun) {
    match n {
        Noun::Atom(a) => {
            w.bit(0);
            mat(w, a);
        }
        Noun::Cell(h, t) => {
            w.bit(1);
            w.bit(0);
            jam_into(w, h);
            jam_into(w, t);
        }
    }
}

// ---------- cue ----------

struct BitReader<'a> {
    data: &'a [u8],
    pos: usize,
}

impl<'a> BitReader<'a> {
    fn remaining(&self) -> usize {
        self.data.len() * 8 - self.pos
    }
    /// A read past the end is a truncated/corrupt frame, never a phantom zero
    /// bit. Treating it as zero made `rub`'s zero-run scan loop forever on a
    /// malformed frame (any byte stream, e.g. a single 0x00, hung the mount).
    fn bit(&mut self) -> Result<u8, TErr> {
        if self.pos >= self.data.len() * 8 {
            return Err(TErr::new(500, "cue: truncated stream"));
        }
        let b = (self.data[self.pos / 8] >> (self.pos % 8)) & 1;
        self.pos += 1;
        Ok(b)
    }
    fn bits(&mut self, n: usize) -> Result<u64, TErr> {
        let mut v = 0u64;
        for i in 0..n {
            v |= (self.bit()? as u64) << i;
        }
        Ok(v)
    }
    fn atom(&mut self, nbits: usize) -> Result<Vec<u8>, TErr> {
        let mut bytes = vec![0u8; nbits.div_ceil(8)];
        for i in 0..nbits {
            if self.bit()? == 1 {
                bytes[i / 8] |= 1 << (i % 8);
            }
        }
        Ok(trim(bytes))
    }
}

fn rub(r: &mut BitReader) -> Result<Vec<u8>, TErr> {
    let mut c = 0usize;
    while r.bit()? == 0 {
        c += 1;
    }
    if c == 0 {
        return Ok(Vec::new()); // atom 0
    }
    // c-1 low bits + an implicit top bit encode the atom's bit length. A run
    // past 64 can't name a length that fits in any real frame, and shifting by
    // it overflowed (a panic on a corrupt frame). Same for a length exceeding
    // the bits actually present: it used to allocate for the claim, not the data.
    if c > 64 {
        return Err(TErr::new(500, "cue: atom length overflow"));
    }
    let low = r.bits(c - 1)?;
    let b = (low | (1u64 << (c - 1))) as usize;
    if b > r.remaining() {
        return Err(TErr::new(500, "cue: truncated atom"));
    }
    r.atom(b)
}

/// Total decoded node budget for `cue()`. Bounds backref DAG expansion so a
/// small cyclic or exponential backref frame cannot OOM-abort the mount.
const MAX_CUE_NODES: usize = 2_000_000;

/// Total decoded atom byte budget for `cue()`, matching the frame cap so
/// backrefs to a large atom cannot multiply it past memory limits.
const MAX_CUE_BYTES: usize = MAX_BODY + 64 * 1024;

pub fn cue(data: &[u8]) -> Result<Noun, TErr> {
    let mut r = BitReader { data, pos: 0 };
    // bit offset -> (noun, subtree node count, subtree atom bytes)
    let mut memo: HashMap<usize, (Noun, usize, usize)> = HashMap::new();
    // An explicit work stack instead of recursion: cells nest as deep as the
    // frame says, and recursing per cell overflowed the thread stack on a
    // deeply nested (or malicious) frame. Combine pops [tail, head] off `done`.
    enum Op {
        Decode,
        Combine(usize),
    }
    let mut ops = vec![Op::Decode];
    let mut done: Vec<(Noun, usize, usize)> = Vec::new();
    let mut total_nodes = 0usize;
    let mut total_bytes = 0usize;
    while let Some(op) = ops.pop() {
        match op {
            Op::Decode => {
                let at = r.pos;
                if r.bit()? == 0 {
                    let raw = rub(&mut r)?;
                    let b_len = raw.len();
                    total_nodes = total_nodes.saturating_add(1);
                    total_bytes = total_bytes.saturating_add(b_len);
                    if total_nodes > MAX_CUE_NODES || total_bytes > MAX_CUE_BYTES {
                        return Err(TErr::new(500, "cue: decoded noun exceeds budget"));
                    }
                    let n = Noun::Atom(raw);
                    memo.insert(at, (n.clone(), 1, b_len));
                    done.push((n, 1, b_len));
                } else if r.bit()? == 0 {
                    ops.push(Op::Combine(at));
                    ops.push(Op::Decode); // tail, decoded second (LIFO)
                    ops.push(Op::Decode); // head, decoded first
                } else {
                    let k = rub(&mut r)?;
                    if k.len() > 8 {
                        return Err(TErr::new(500, "cue: bad backref"));
                    }
                    let mut b = [0u8; 8];
                    for (i, x) in k.iter().enumerate() {
                        b[i] = *x;
                    }
                    let idx = u64::from_le_bytes(b) as usize;
                    let (n, n_nodes, n_bytes) = memo
                        .get(&idx)
                        .ok_or_else(|| TErr::new(500, "cue: bad backref"))?;
                    // Check the expanded budget BEFORE cloning the subtree.
                    total_nodes = total_nodes.saturating_add(*n_nodes);
                    total_bytes = total_bytes.saturating_add(*n_bytes);
                    if total_nodes > MAX_CUE_NODES || total_bytes > MAX_CUE_BYTES {
                        return Err(TErr::new(500, "cue: decoded noun exceeds budget"));
                    }
                    done.push((n.clone(), *n_nodes, *n_bytes));
                }
            }
            Op::Combine(at) => {
                let t = done.pop();
                let h = done.pop();
                let (Some((h, h_nodes, h_bytes)), Some((t, t_nodes, t_bytes))) = (h, t) else {
                    return Err(TErr::new(500, "cue: bad stream"));
                };
                total_nodes = total_nodes.saturating_add(1);
                if total_nodes > MAX_CUE_NODES {
                    return Err(TErr::new(500, "cue: decoded noun exceeds budget"));
                }
                let sub_nodes = h_nodes.saturating_add(t_nodes).saturating_add(1);
                let sub_bytes = h_bytes.saturating_add(t_bytes);
                let n = cell(h, t);
                memo.insert(at, (n.clone(), sub_nodes, sub_bytes));
                done.push((n, sub_nodes, sub_bytes));
            }
        }
    }
    done.pop().map(|(n, _, _)| n).ok_or_else(|| TErr::new(500, "cue: empty stream"))
}

// ---------- framing ----------

/// The largest frame recv_frame accepts: one MAX_BODY reply plus room for its
/// mark and status.
const MAX_FRAME: usize = MAX_BODY + 64 * 1024;

fn send_frame(sock: &mut UnixStream, mark: &str, noun: &Noun) -> std::io::Result<()> {
    let body = jam(&cell(cord(mark), noun.clone()));
    let mut frame = Vec::with_capacity(5 + body.len());
    frame.push(0u8);
    frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
    frame.extend_from_slice(&body);
    sock.write_all(&frame)
}

/// A frame read straight off a socket, as the stand-in ships of the tests read a request.
#[cfg(test)]
fn recv_frame(sock: &mut UnixStream) -> Result<Noun, TErr> {
    read_frame(sock)
}

/// How long a reply is waited for before the call gives up on it. Generous on
/// purpose: a request can trigger a remote peek, which the nexus bounds at
/// ~s30, and a loaded pier has been measured answering in ~12s. This is a
/// wedge-breaker, not a latency budget.
const REPLY_WAIT: Duration = Duration::from_secs(120);

/// How long one read on the socket waits before the reader looks up to see
/// whether it has been told to leave.
const READ_STEP: Duration = Duration::from_millis(250);

/// The socket as a call reads its reply from it: in short waits, so that it
/// can be told to leave the reply to the drainer (`leave_to_drainer`) without
/// the socket being shut under it, and gives up by itself after REPLY_WAIT.
struct Reply<'a> {
    sock: &'a mut UnixStream,
    left: &'a AtomicBool,
    until: Instant,
    //  how much of the reply has been read, and its header as far as it came:
    //  what the drainer is still to read follows from the two (`owed`)
    seen: usize,
    head: [u8; 5],
    //  the ship closed its end, or the socket failed: nothing more will come
    gone: bool,
}

/// What the ship has still to write of a reply a call stopped reading.
#[derive(Debug, PartialEq)]
enum Owed {
    /// The whole frame, header first.
    Frame,
    /// This many bytes of its body.
    Rest(usize),
    /// Nothing: the frame was read whole, or the ship closed the socket.
    Nothing,
    /// The read stopped inside the header, or the header made no sense.
    Unknown,
}

impl<'a> Reply<'a> {
    fn new(sock: &'a mut UnixStream, left: &'a AtomicBool) -> Self {
        Reply { sock, left, until: Instant::now() + REPLY_WAIT, seen: 0, head: [0; 5], gone: false }
    }

    fn owed(&self) -> Owed {
        if self.gone {
            return Owed::Nothing;
        }
        if self.seen == 0 {
            return Owed::Frame;
        }
        let len = u32::from_le_bytes([self.head[1], self.head[2], self.head[3], self.head[4]]) as usize;
        if self.seen < 5 || self.head[0] != 0 || len > MAX_FRAME {
            return Owed::Unknown;
        }
        match (5 + len).saturating_sub(self.seen) {
            0 => Owed::Nothing,
            n => Owed::Rest(n),
        }
    }
}

impl Read for Reply<'_> {
    fn read(&mut self, buf: &mut [u8]) -> std::io::Result<usize> {
        loop {
            if self.left.load(Ordering::SeqCst) {
                return Err(std::io::Error::other("the reply was left to be drained"));
            }
            match self.sock.read(buf) {
                Err(e) if matches!(e.kind(), std::io::ErrorKind::WouldBlock | std::io::ErrorKind::TimedOut) => {
                    if Instant::now() >= self.until {
                        return Err(e);
                    }
                }
                Ok(0) => {
                    self.gone = true;
                    return Ok(0);
                }
                Err(e) if e.kind() != std::io::ErrorKind::Interrupted => {
                    self.gone = true;
                    return Err(e);
                }
                Ok(n) => {
                    for (i, b) in buf[..n].iter().enumerate() {
                        if self.seen + i < 5 {
                            self.head[self.seen + i] = *b;
                        }
                    }
                    self.seen += n;
                    return Ok(n);
                }
                r => return r,
            }
        }
    }
}

/// How long the drainer holds a socket open for a reply the ship still owes.
/// Longer than REPLY_WAIT: past it the ship was never going to answer.
const DRAIN_SECS: u32 = 150;

/// Hands a socket the ship still owes a reply on to a small program of its
/// own, which reads what is owed and then closes. It lets go DRAIN_SECS later
/// if that has not come, or when the ship closes. It is not this process's to end: it outlives an exit, which is
/// its point. Closing such a socket instead, by a shutdown or by exiting, is
/// what crashes the ship: vere writes the reply into the dead pipe and its
/// %lick error handler recurses until the stack is gone. With the reply read,
/// nothing is owed and the close is a clean one.
///
/// `false` when the program could not be started. The socket is then closed
/// as it used to be, there being nothing better.
fn leave_to_drainer(sock: UnixStream, owed: Owed) -> bool {
    use std::os::unix::process::CommandExt;
    use std::process::{Command, Stdio};
    //  The reader is the shell's child, so the shell can end it by a process
    //  id that cannot have become another program's. fd 3 because a shell
    //  gives a background command /dev/null for its stdin.
    //  It ends by ending its whole group, which is its own (below), so the
    //  timer does not stay behind. By SIGKILL: the mount blocks SIGTERM to
    //  wait for it (`block_term_signals`), and what it starts is given the
    //  same mask.
    //  The reader stops at the end of the frame, since the ship does not
    //  close its end after a reply and a reader that waited for that would
    //  hold the connection for all of DRAIN_SECS. dd takes the header a byte
    //  at a time so as to read none of the body with it.
    let read = match owed {
        Owed::Nothing => return false,
        Owed::Frame => "{ set -- $(dd bs=1 count=5 2>/dev/null | od -An -tu1); [ $# -eq 5 ] && head -c $(($2 + $3 * 256 + $4 * 65536 + $5 * 16777216)); }".to_string(),
        Owed::Rest(n) => format!("head -c {n}"),
        Owed::Unknown => "cat".to_string(),
    };
    let script = format!(
        "exec 3<&0 </dev/null; {read} <&3 >/dev/null & c=$!; exec 3<&-; (sleep {DRAIN_SECS}; kill -9 $c) 2>/dev/null & wait $c; kill -9 0"
    );
    //  The wait a call reads in (READ_STEP) is the socket's own, and the
    //  reader would be given it too, and stop at its first empty read. Any
    //  call still reading must have been told to leave before this, or its
    //  next read would never return.
    let _ = sock.set_read_timeout(None);
    let fd = std::os::fd::OwnedFd::from(sock);
    Command::new("/bin/sh")
        .arg("-c")
        .arg(script)
        .stdin(Stdio::from(fd))
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        //  not in this program's folder (inside an AppImage that is the old
        //  image's mount) and not in its process group (a Ctrl-C in a
        //  terminal is sent to the whole group)
        .current_dir("/")
        .process_group(0)
        .spawn()
        .is_ok()
}

/// Read one frame, returning the payload noun (strips the outer `[mark noun]`).
fn read_frame(sock: &mut impl Read) -> Result<Noun, TErr> {
    let mut hdr = [0u8; 5];
    sock.read_exact(&mut hdr)
        .map_err(|e| TErr::new(0, format!("lick read: {e}")))?;
    if hdr[0] != 0 {
        return Err(TErr::new(500, "lick: bad frame version"));
    }
    let len = u32::from_le_bytes([hdr[1], hdr[2], hdr[3], hdr[4]]) as usize;
    // The length comes from the peer. Check it before allocating, or one bad
    // header asks for 4 GiB. The margin covers the jam framing around a body.
    if len > MAX_FRAME {
        return Err(TErr::new(500, format!("lick: frame of {len} bytes is over the cap")));
    }
    let mut body = vec![0u8; len];
    sock.read_exact(&mut body)
        .map_err(|e| TErr::new(0, format!("lick read body: {e}")))?;
    let framed = cue(&body)?;
    // framed = [mark payload]. Return payload
    framed
        .tail()
        .cloned()
        .ok_or_else(|| TErr::new(500, "lick: frame not a cell"))
}

// ---------- transport ----------

pub struct LickTransport {
    sock_path: String,
    our: String,
    conn: Mutex<Option<UnixStream>>,
    //  A second handle on the live socket, kept so that a socket the ship
    //  still owes a reply on can be handed to the drainer from OUTSIDE the
    //  conn mutex, which a blocked in-flight read holds (`leave_to_drainer`).
    shut: Mutex<Option<UnixStream>>,
    //  Set when a reply still owed was handed to the drainer: the call that
    //  was reading it stops, without the socket being shut.
    left: AtomicBool,
    //  Set by quiesce(): once up, call() issues no new request and opens no new
    //  socket, so the reply already in flight is the LAST thing the ship writes
    //  to us. We read it to completion, then half-close, instead of vanishing
    //  mid-write and driving the ship's bail handler into a stack overflow.
    quiescing: AtomicBool,
}

impl LickTransport {
    /// `sock_path` is the pier-relative socket (…/.urb/dev/grubbery/lattice/fs).
    /// `our` is the ship @p (the caller knows it, e.g. from a one-time scry).
    pub fn new(sock_path: &str, our: &str) -> Self {
        LickTransport {
            sock_path: sock_path.to_string(),
            our: our.to_string(),
            conn: Mutex::new(None),
            shut: Mutex::new(None),
            left: AtomicBool::new(false),
            quiescing: AtomicBool::new(false),
        }
    }

    /// One request/response round-trip. Reconnects once on a dropped socket
    /// for idempotent (GET) calls, or when sending on a stale pooled socket
    /// fails with BrokenPipe/ConnectionReset before the server could see it.
    /// Never retries a POST after `send_frame` succeeded.
    fn call(&self, req: &Noun, idempotent: bool, can_retry: bool) -> Result<Noun, TErr> {
        //  Winding down: open no new socket and send no new request. The reply
        //  to whatever is already in flight is the last write we take from the
        //  ship; a fresh request here would be exactly the mid-write we are
        //  trying to avoid.
        if self.quiescing.load(Ordering::SeqCst) {
            return Err(TErr::new(0, "lick: transport is shutting down"));
        }
        let mut guard = self.conn.lock().unwrap();
        //  Re-check after acquiring conn: quiesce() may have finished draining
        //  and shut the socket while this caller was waiting on the lock.
        if self.quiescing.load(Ordering::SeqCst) {
            return Err(TErr::new(0, "lick: transport is shutting down"));
        }
        let reused = guard.is_some();
        if guard.is_none() {
            let s = UnixStream::connect(&self.sock_path)
                .map_err(|e| TErr::new(0, format!("lick connect {}: {e}", self.sock_path)))?;
            //  Without a deadline a nexus that accepts the connection but never
            //  replies wedges the mount FOREVER: this mutex is held across
            //  send+recv, and refresh runs on the FUSE path, so every later
            //  operation queues behind the stuck read. The reply is read in
            //  short waits up to REPLY_WAIT (`Reply`). On expiry the caller
            //  leaves the socket to the drainer and reconnects once.
            let _ = s.set_read_timeout(Some(READ_STEP));
            let _ = s.set_write_timeout(Some(REPLY_WAIT));
            //  Keep a side handle for quiesce() to shut down out-of-band.
            *self.shut.lock().unwrap() = s.try_clone().ok();
            *guard = Some(s);
        }
        let sock = guard.as_mut().unwrap();
        if let Err(e) = send_frame(sock, "req", req) {
            let stale_pipe = reused
                && matches!(
                    e.kind(),
                    std::io::ErrorKind::BrokenPipe | std::io::ErrorKind::ConnectionReset
                );
            *guard = None;
            *self.shut.lock().unwrap() = None;
            drop(guard);
            if can_retry && (idempotent || stale_pipe) {
                return self.call(req, idempotent, false);
            }
            return Err(TErr::new(0, format!("lick send: {e}")));
        }
        let mut reply = Reply::new(sock, &self.left);
        let got = read_frame(&mut reply);
        if got.is_err() {
            //  The request went and its reply did not come whole: the ship may
            //  still write it. The socket is not closed under that write. It
            //  goes to the drainer with what is still owed on it (quiesce
            //  sends it there itself if this call does not get this far), and
            //  the next call starts on a fresh one.
            let owed = reply.owed();
            if let Some(s) = self.shut.lock().unwrap().take() {
                leave_to_drainer(s, owed);
            }
            *guard = None;
        }
        match got {
            Ok(reply) => Ok(reply),
            Err(_) if can_retry && idempotent => {
                drop(guard);
                self.call(req, idempotent, false) // reconnect once
            }
            Err(e) => Err(e),
        }
    }

    /// Stop issuing requests, let any reply in flight be read to completion
    /// within `bound`, then shut the socket down cleanly. A reply that has not
    /// come by then is left to the drainer, and the socket is not shut. See the trait's
    /// `quiesce` for why this matters (it keeps the ship from segfaulting on
    /// the broken pipe a bare drop would leave behind).
    fn quiesce_inner(&self, bound: Duration) {
        //  No new request opens a socket or writes from here on.
        self.quiescing.store(true, Ordering::SeqCst);
        let deadline = Instant::now() + bound;
        loop {
            //  The conn lock is held for exactly as long as a call() is in
            //  flight. Getting it means no reply is mid-read: either none was
            //  running, or the last one finished and its reply was read whole.
            if let Ok(mut g) = self.conn.try_lock() {
                if let Some(s) = g.take() {
                    //  Orderly: the ship sees EOF, not a write into a dead
                    //  pipe. Both directions, since nothing more will be read.
                    let _ = s.shutdown(Shutdown::Both);
                }
                *self.shut.lock().unwrap() = None;
                return;
            }
            if Instant::now() >= deadline {
                break;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        //  A call is still in flight at the bound: the ship has the request
        //  and has not answered. Shutting the socket now, or exiting with it
        //  open, is the dead pipe the ship crashes on when it does answer, and
        //  a slow ship takes longer than any bound an exit can wait. So the
        //  socket goes to the drainer, which outlives this process, and the
        //  call reading it is told to stop. That is also what keeps a stuck
        //  FUSE op from holding exit open past the bound.
        self.left.store(true, Ordering::SeqCst);
        //  The call knows how much of the reply it read, so it is the one to
        //  hand the socket over, at its next look (READ_STEP). Only if it
        //  does not, being stuck somewhere else, is it done from here, to a
        //  drainer that reads until the ship closes or its time is up.
        let handed = Instant::now() + READ_STEP * 3;
        while Instant::now() < handed {
            if self.conn.try_lock().is_ok() {
                return;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
        let side = self.shut.lock().unwrap().take();
        if let Some(s) = side {
            if let Ok(again) = s.try_clone() {
                if !leave_to_drainer(s, Owed::Unknown) {
                    let _ = again.shutdown(Shutdown::Both);
                }
            } else {
                let _ = s.shutdown(Shutdown::Both);
            }
        }
    }

    /// Build `[verb path query body]` and unpack the `[status body]` reply.
    fn exchange(&self, verb: &str, path: &str, query: &[(&str, &str)], body: &[u8]) -> Result<Vec<u8>, TErr> {
        // The nexus splits the query on raw '&'/'=' (no url-decoding, since page
        // names are @ta and can't contain them). A value carrying either would
        // silently retarget the op (`rm 'a&b.md'` becoming a delete of page `a`),
        // so refuse it here. The server would reject the name anyway.
        if query.iter().any(|(_, v)| v.contains('&') || v.contains('=')) {
            return Err(TErr::new(400, "lick: '&'/'=' not allowed in a page name"));
        }
        let qs = query
            .iter()
            .map(|(k, v)| format!("{k}={v}"))
            .collect::<Vec<_>>()
            .join("&");
        let req = cell(
            cord(verb),
            cell(cord(path), cell(cord(&qs), Noun::Atom(trim(body.to_vec())))),
        );
        let reply = self.call(&req, verb == "GET", true)?;
        let status = reply.head().map(|h| h.as_u64()).unwrap_or(500);
        let rbody = reply.tail().map(|t| t.as_string()).unwrap_or_default();
        if (200..300).contains(&status) {
            Ok(rbody.into_bytes())
        } else {
            Err(TErr::new(status as u16, rbody))
        }
    }
}

impl Transport for LickTransport {
    fn get_bytes(&self, path: &str, query: &[(&str, &str)]) -> Result<Vec<u8>, TErr> {
        self.exchange("GET", path, query, b"")
    }
    fn post(&self, path: &str, query: &[(&str, &str)], body: &[u8]) -> Result<Vec<u8>, TErr> {
        self.exchange("POST", path, query, body)
    }
    fn ship(&self) -> Result<String, TErr> {
        Ok(self.our.clone())
    }
    fn quiesce(&self, bound: Duration) {
        self.quiesce_inner(bound);
    }
    // watch: a future enhancement. The nexus can lick-spit change frames on a
    // second port. For now freshness rides the core's TTL poll (no-op default),
    // which asks beacon-rev before it dumps, so a quiet ship costs one tiny
    // request per poll rather than a page-dump holding this one connection.
}

#[cfg(test)]
mod tests {
    use super::*;

    fn num(n: u64) -> Noun {
        Noun::Atom(trim(n.to_le_bytes().to_vec()))
    }

    fn atom(n: u64) -> Noun {
        num(n)
    }

    #[test]
    fn jam_vectors() {
        // verified against gub/man/lick-echo's reference impl
        assert_eq!(jam(&atom(0)), vec![2]);
        assert_eq!(jam(&atom(1)), vec![12]);
        assert_eq!(jam(&cord("a")), vec![240, 48]);
        assert_eq!(jam(&cell(atom(1), atom(1))), vec![49, 3]);
        assert_eq!(
            jam(&cell(cord("req"), cord("hi"))),
            vec![1, 79, 174, 44, 14, 30, 45, 13]
        );
        assert_eq!(
            jam(&cell(cord("GET"), cord("/x"))),
            vec![1, 239, 168, 136, 10, 254, 5, 15]
        );
    }

    #[test]
    fn cue_roundtrips() {
        let cases = vec![
            atom(0),
            atom(1),
            atom(1_000_000),
            cord("hello world"),
            cell(cord("res"), num(200)),
            cell(num(200), cord("# a markdown page\n\nwith body\n")),
            cell(cord("GET"), cell(cord("/apps/lattice/page-tree"), cell(cord(""), cord("")))),
        ];
        for n in cases {
            assert_eq!(cue(&jam(&n)).unwrap(), n, "roundtrip {n:?}");
        }
    }

    #[test]
    fn cue_large_atom() {
        // a KB-scale cord must survive jam/cue (page bodies)
        let big = "x".repeat(4096);
        let n = cell(num(200), cord(&big));
        let back = cue(&jam(&n)).unwrap();
        assert_eq!(back.tail().unwrap().as_string(), big);
    }

    #[test]
    fn cue_rejects_malformed_frames() {
        // each of these was a production defect on a corrupt/hostile frame:
        assert!(cue(&[]).is_err()); // infinite loop (phantom zero bits)
        assert!(cue(&[0x00]).is_err()); // infinite loop in rub's zero-run scan
        // (a 72-zero-bit run is cue_rejects_an_atom_length_it_cannot_represent's:
        // here it was refused by running out of input, guard or no guard)
        // 0x55 = LSB-first bits 1,0,1,0… = an endless nest of cell tags:
        // stack overflow in the recursive cue
        assert!(cue(&vec![0x55; 200_000]).is_err());
    }

    #[test]
    fn lick_query_refuses_metacharacters() {
        // the nexus splits the query on raw '&'/'=', so a name carrying either
        // would silently retarget the op. The guard fires before any I/O.
        let t = LickTransport::new("/nonexistent/lattice/sock", "~zod");
        for bad in ["a&b", "a=b", "x&", "=y"] {
            let e = t.get_bytes("/x", &[("name", bad)]).unwrap_err();
            assert_eq!(e.code, 400, "{bad} must be refused with 400");
        }
    }

    #[test]
    fn frame_roundtrip_over_a_socketpair() {
        let (mut a, mut b) = UnixStream::pair().unwrap();
        // recv_frame has no timeout of its own, so give the test one: a frame
        // that never arrives must fail this test, not hang it.
        b.set_read_timeout(Some(std::time::Duration::from_secs(5))).unwrap();
        let n = cell(num(200), cord("# a page body\n"));
        send_frame(&mut a, "res", &n).unwrap();
        assert_eq!(recv_frame(&mut b).unwrap(), n);
        // and a wrong version byte is rejected, not misread as a length
        a.write_all(&[1, 0, 0, 0, 0]).unwrap();
        assert!(recv_frame(&mut b).is_err());
        // and a length past the cap is refused before anything is allocated
        a.write_all(&[0, 0xff, 0xff, 0xff, 0xff]).unwrap();
        let e = recv_frame(&mut b).unwrap_err();
        assert!(e.msg.contains("over the cap"), "{}", e.msg);
    }

    #[test]
    fn noun_accessors_read_the_reply_shape() {
        // exchange() takes the status from head() and the body from tail(). A
        // status read as 0 (or as a constant) turns a rejected save into a
        // reported success, and the user's bytes are gone.
        let reply = cell(num(404), cord("no such page"));
        assert_eq!(reply.head().unwrap().as_u64(), 404);
        assert_eq!(reply.tail().unwrap().as_string(), "no such page");
        assert_eq!(num(200).as_u64(), 200);
        assert_eq!(num(u64::MAX).as_u64(), u64::MAX);
        assert_eq!(atom(0).as_u64(), 0);
        // an atom has no head/tail, and a cell is neither a number nor a cord
        assert!(atom(7).head().is_none() && atom(7).tail().is_none());
        assert_eq!(cell(num(1), num(2)).as_u64(), 0);
        assert_eq!(cell(num(1), num(2)).as_string(), "");
    }

    #[test]
    fn cue_rejects_an_atom_length_it_cannot_represent() {
        // cue eats bit 0 as the atom/cell tag, so bits 1..=65 are rub's zero
        // run: 65 long, claiming a bit-length that overflows the u64 shift used
        // to rebuild it. That claim must be rejected on its own merits, not
        // merely because the frame also happens to run out of bits.
        let mut frame = vec![0u8; 8]; // bits 0..63 zero
        frame.push(0x04); // bits 64,65 zero; bit 66 = 1  ->  a 65-long run
        frame.extend_from_slice(&[0xFF; 9]); // and plenty of payload behind it
        assert!(cue(&frame).is_err());
    }

    #[test]
    fn lick_reconnects_once_when_the_socket_is_dropped() {
        // the nexus restarts and the pooled connection dies mid-mount. One
        // silent reconnect keeps the mount alive; without it every FUSE op
        // after a ship restart fails until remount.
        let dir = std::env::temp_dir().join(format!("lattice-fs-lick-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let seen = std::sync::Arc::new(Mutex::new(Vec::new()));
        let sink = seen.clone();
        std::thread::spawn(move || {
            let mut it = l.incoming();
            // first connection: read the request, then die without replying
            if let Some(Ok(mut s)) = it.next() {
                s.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok();
                if let Ok(req) = recv_frame(&mut s) {
                    sink.lock().unwrap().push(req);
                }
            }
            // second and third: answer properly
            for _ in 0..2 {
                if let Some(Ok(mut s)) = it.next() {
                    s.set_read_timeout(Some(std::time::Duration::from_secs(5))).ok();
                    if let Ok(req) = recv_frame(&mut s) {
                        sink.lock().unwrap().push(req);
                    }
                    let _ = send_frame(&mut s, "res", &cell(num(200), cord("the body")));
                }
            }
        });

        let t = LickTransport::new(path.to_str().unwrap(), "~zod");
        assert_eq!(t.ship().unwrap(), "~zod");
        assert_eq!(t.get_bytes("/apps/lattice/page-source", &[("name", "n")]).unwrap(), b"the body");
        // a POST carries its body over the same exchange
        assert_eq!(t.post("/apps/lattice/page-save", &[("name", "n")], b"# page").unwrap(), b"the body");

        let seen = seen.lock().unwrap();
        assert_eq!(seen.len(), 3, "the dropped connection must be retried exactly once");
        let post = &seen[2];
        assert_eq!(post.head().unwrap().as_string(), "POST");
        assert_eq!(post.tail().unwrap().tail().unwrap().tail().unwrap().as_string(), "# page");
        // and the request shape is [verb path query body]
        let q = &seen[1];
        assert_eq!(q.head().unwrap().as_string(), "GET");
        let rest = q.tail().unwrap();
        assert_eq!(rest.head().unwrap().as_string(), "/apps/lattice/page-source");
        assert_eq!(rest.tail().unwrap().head().unwrap().as_string(), "name=n");
        drop(seen);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn lick_retries_at_most_once_before_giving_up() {
        // the reconnect is ONE retry, not a loop. A nexus that is down must
        // surface an error; retrying forever would spin holding the connection
        // mutex and wedge every FUSE op behind it.
        let dir = std::env::temp_dir().join(format!("lattice-fs-lick-dead-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        // accept and immediately hang up, every time, counting the attempts
        let accepts = std::sync::Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let n = accepts.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                n.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
                drop(s);
            }
        });
        let t = LickTransport::new(path.to_str().unwrap(), "~zod");
        let e = t.get_bytes("/x", &[("name", "n")]).unwrap_err();
        assert_ne!(e.code, 400, "not the query guard: a real transport failure");
        // the first try and ONE retry: two connections, never three. The
        // accept thread may trail the client by a moment, so let it settle.
        let count = || accepts.load(std::sync::atomic::Ordering::SeqCst);
        for _ in 0..100 {
            if count() >= 2 { break; }
            std::thread::sleep(std::time::Duration::from_millis(10));
        }
        std::thread::sleep(std::time::Duration::from_millis(100));
        assert_eq!(count(), 2, "one try plus exactly one retry");
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn quiesce_lets_an_in_flight_reply_finish_then_half_closes() {
        // This is the crash mitigation. A reply already in flight MUST be read
        // to completion and the socket shut down cleanly, so the ship sees an
        // orderly EOF instead of a write into a dead pipe (which re-enters its
        // %lick error handler until the stack overflows and it segfaults).
        use std::sync::atomic::AtomicBool;
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("lattice-fs-q1-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();

        let saw_clean_eof = Arc::new(AtomicBool::new(false));
        let srv_eof = saw_clean_eof.clone();
        std::thread::spawn(move || {
            if let Some(Ok(mut s)) = l.incoming().next() {
                s.set_read_timeout(Some(Duration::from_secs(5))).ok();
                if recv_frame(&mut s).is_ok() {
                    // hold the reply back so quiesce overlaps the client's read
                    std::thread::sleep(Duration::from_millis(300));
                    let _ = send_frame(&mut s, "res", &cell(num(200), cord("the body")));
                    // the client must read that reply, then half-close: our
                    // next read is a clean EOF (0 bytes), never a reset we were
                    // mid-write into.
                    let mut buf = [0u8; 1];
                    if let Ok(0) = s.read(&mut buf) {
                        srv_eof.store(true, Ordering::SeqCst);
                    }
                }
            }
        });

        let t = Arc::new(LickTransport::new(path.to_str().unwrap(), "~zod"));
        let t2 = t.clone();
        let caller = std::thread::spawn(move || {
            t2.get_bytes("/apps/lattice/beacon-rev", &[]).unwrap()
        });
        // let the call connect, send, and enter the blocking read
        std::thread::sleep(Duration::from_millis(100));
        // quiesce overlaps the in-flight read; it must wait for it, not yank
        // the socket out from under it
        t.quiesce(Duration::from_secs(2));

        let body = caller.join().unwrap();
        assert_eq!(body, b"the body", "the in-flight reply must be read to completion");
        for _ in 0..100 {
            if saw_clean_eof.load(Ordering::SeqCst) {
                break;
            }
            std::thread::sleep(Duration::from_millis(10));
        }
        assert!(
            saw_clean_eof.load(Ordering::SeqCst),
            "quiesce must shut the socket down cleanly, not reset it mid-write"
        );
        // after quiesce, a new request is refused fast and opens no socket
        let e = t.get_bytes("/x", &[]).unwrap_err();
        assert!(e.msg.contains("shutting down"), "{}", e.msg);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reply_owed_at_the_bound_is_drained_and_the_socket_not_shut() {
        // The ship is slow: it answers after quiesce's bound has passed. The
        // socket must still be open then, and the reply must be read by
        // someone, or the ship's write lands in a dead pipe (which crashes a
        // real one). The drainer is a program apart, so it would do the same
        // had this process exited meanwhile.
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("lattice-fs-q3-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let Some(Ok(mut s)) = l.incoming().next() else { return };
            let _ = recv_frame(&mut s);
            std::thread::sleep(Duration::from_millis(1500));
            // a reply larger than a socket buffer: writing it all needs a reader
            let big = Noun::Atom(vec![b'x'; 1 << 20]);
            let wrote = send_frame(&mut s, "res", &cell(Noun::Atom(vec![200]), big));
            // written whole, so it was read whole. The drainer then closes,
            // and does not hold the connection until its time is up
            s.set_read_timeout(Some(Duration::from_secs(5))).ok();
            let mut one = [0u8; 1];
            let after = s.read(&mut one);
            let _ = tx.send(match (wrote, after) {
                (Err(e), _) => Err(format!("the reply could not be written: {e}")),
                (Ok(()), Ok(0)) => Ok(()),
                (Ok(()), Ok(_)) => Err("something was written to the ship".into()),
                (Ok(()), Err(_)) => Err("the socket was still held after the reply was read".into()),
            });
        });

        let t = Arc::new(LickTransport::new(path.to_str().unwrap(), "~zod"));
        let t2 = t.clone();
        let caller = std::thread::spawn(move || t2.get_bytes("/x", &[]).is_err());
        std::thread::sleep(Duration::from_millis(100));
        let start = Instant::now();
        t.quiesce(Duration::from_millis(300));
        assert!(start.elapsed() < Duration::from_secs(1), "quiesce keeps to its bound");
        // the call that was reading stops soon after, with no reply
        assert!(caller.join().unwrap());
        assert!(start.elapsed() < Duration::from_millis(1200), "the stuck call is let go before the ship answers: {:?}", start.elapsed());
        rx.recv_timeout(Duration::from_secs(10)).expect("the ship's side finished").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_reply_half_read_at_the_bound_is_drained_to_its_end() {
        // The ship is partway through a reply when quiesce's bound passes: the
        // call has read the header and some of the body. The drainer is told
        // how much is left, reads that, and closes.
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("lattice-fs-q4-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let (tx, rx) = std::sync::mpsc::channel::<Result<(), String>>();
        std::thread::spawn(move || {
            let Some(Ok(mut s)) = l.incoming().next() else { return };
            let _ = recv_frame(&mut s);
            let body = jam(&cell(cord("res"), cell(Noun::Atom(vec![200]), Noun::Atom(vec![b'x'; 1 << 20]))));
            let mut frame = vec![0u8];
            frame.extend_from_slice(&(body.len() as u32).to_le_bytes());
            frame.extend_from_slice(&body);
            let wrote = s.write_all(&frame[..1000]).and_then(|()| {
                std::thread::sleep(Duration::from_millis(1500));
                s.write_all(&frame[1000..])
            });
            s.set_read_timeout(Some(Duration::from_secs(5))).ok();
            let mut one = [0u8; 1];
            let after = s.read(&mut one);
            let _ = tx.send(match (wrote, after) {
                (Err(e), _) => Err(format!("the reply could not be written: {e}")),
                (Ok(()), Ok(0)) => Ok(()),
                (Ok(()), Ok(_)) => Err("something was written to the ship".into()),
                (Ok(()), Err(_)) => Err("the socket was still held after the reply was read".into()),
            });
        });

        let t = Arc::new(LickTransport::new(path.to_str().unwrap(), "~zod"));
        let t2 = t.clone();
        let caller = std::thread::spawn(move || t2.get_bytes("/x", &[]).is_err());
        std::thread::sleep(Duration::from_millis(100));
        t.quiesce(Duration::from_millis(300));
        assert!(caller.join().unwrap());
        rx.recv_timeout(Duration::from_secs(10)).expect("the ship's side finished").unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn what_is_owed_follows_from_what_was_read() {
        let (mut a, _b) = UnixStream::pair().unwrap();
        let left = AtomicBool::new(false);
        let mut r = Reply::new(&mut a, &left);
        assert_eq!(r.owed(), Owed::Frame);
        r.seen = 3;
        assert_eq!(r.owed(), Owed::Unknown);
        r.head = [0, 10, 0, 0, 0];
        r.seen = 5;
        assert_eq!(r.owed(), Owed::Rest(10));
        r.seen = 9;
        assert_eq!(r.owed(), Owed::Rest(6));
        r.seen = 15;
        assert_eq!(r.owed(), Owed::Nothing);
        r.head[0] = 1;
        assert_eq!(r.owed(), Owed::Unknown);
        // a ship that closed owes nothing, whatever was read
        r.gone = true;
        assert_eq!(r.owed(), Owed::Nothing);
    }

    #[test]
    fn quiesce_returns_within_bound_when_a_call_is_wedged() {
        // A stuck in-flight op must not hold exit open. The server reads the
        // request and never replies; the call is blocked reading, holding the
        // conn mutex. quiesce cannot take that mutex, so it leaves the socket
        // to the drainer and tells the read to stop, and returns well within
        // its bound.
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("lattice-fs-q2-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        std::thread::spawn(move || {
            if let Some(Ok(mut s)) = l.incoming().next() {
                s.set_read_timeout(Some(Duration::from_secs(10))).ok();
                let _ = recv_frame(&mut s); // read the request, then never reply
                std::thread::sleep(Duration::from_secs(10));
            }
        });

        let t = Arc::new(LickTransport::new(path.to_str().unwrap(), "~zod"));
        let t2 = t.clone();
        let caller = std::thread::spawn(move || {
            let _ = t2.get_bytes("/x", &[]); // blocks in the read until quiesce
        });
        std::thread::sleep(Duration::from_millis(100)); // let the call enter the read

        let start = Instant::now();
        t.quiesce(Duration::from_secs(1));
        let elapsed = start.elapsed();
        assert!(
            elapsed < Duration::from_secs(3),
            "quiesce must not hang past its bound on a wedged call: {elapsed:?}"
        );
        // the stuck read was told to stop, so the caller returns rather than
        // waiting out REPLY_WAIT
        caller.join().unwrap();
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn cue_rejects_backref_dag_bomb_before_oom() {
        // Build a tiny jam frame with 25 nested doubling cells using backrefs:
        // cell_0 = [0 0], cell_k = [backref(cell_{k-1}) backref(cell_{k-1})].
        // Without a decoded node budget, this expands to 2^26 nodes and OOMs.
        let mut w = BitWriter::new();
        let depth = 25usize;
        // Write `depth` cell tags (1, 0) for the spine: each cell's head is the
        // next smaller cell (or base atom 0), and its tail is a backref to that
        // head's bit offset.
        let mut offsets = Vec::with_capacity(depth + 1);
        for _ in 0..depth {
            offsets.push(w.nbits);
            w.bit(1);
            w.bit(0);
        }
        // Base atom 0 at offsets[depth]
        offsets.push(w.nbits);
        w.bit(0);
        mat(&mut w, &[]);
        // Now emit the tail backref for each cell from innermost to outermost,
        // pointing to the immediately preceding head offset (which is already
        // memoized when Combine finishes it).
        for i in (0..depth).rev() {
            let target = offsets[i + 1] as u64;
            w.bit(1);
            w.bit(1);
            mat(&mut w, &trim(target.to_le_bytes().to_vec()));
        }
        assert!(w.buf.len() < 200, "bomb frame must be tiny: {} bytes", w.buf.len());
        let e = cue(&w.buf).unwrap_err();
        assert!(e.msg.contains("budget"), "expected budget refusal, got: {}", e.msg);
    }

    #[test]
    fn lick_never_retries_post_after_send_frame_succeeded() {
        use std::sync::atomic::AtomicUsize;
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("lattice-fs-post-once-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let received = Arc::new(AtomicUsize::new(0));
        let rec = received.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                let Ok(mut s) = s else { break };
                s.set_read_timeout(Some(Duration::from_secs(5))).ok();
                if recv_frame(&mut s).is_ok() {
                    rec.fetch_add(1, Ordering::SeqCst);
                }
                // Drop without replying after receiving the POST.
            }
        });

        let t = LickTransport::new(path.to_str().unwrap(), "~zod");
        assert!(t.post("/apps/lattice/page-save", &[("name", "n")], b"body").is_err());
        std::thread::sleep(Duration::from_millis(50));
        assert_eq!(
            received.load(Ordering::SeqCst),
            1,
            "a POST must never be retried after send_frame succeeded"
        );
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn call_rechecks_quiescing_after_acquiring_conn_lock() {
        use std::sync::atomic::AtomicUsize;
        use std::sync::Arc;
        let dir = std::env::temp_dir().join(format!("lattice-fs-q-race-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("fs");
        let l = std::os::unix::net::UnixListener::bind(&path).unwrap();
        let accepts = Arc::new(AtomicUsize::new(0));
        let acc = accepts.clone();
        std::thread::spawn(move || {
            for s in l.incoming() {
                acc.fetch_add(1, Ordering::SeqCst);
                drop(s);
            }
        });

        let t = Arc::new(LickTransport::new(path.to_str().unwrap(), "~zod"));
        let guard = t.conn.lock().unwrap();
        let t2 = t.clone();
        let waiter = std::thread::spawn(move || t2.get_bytes("/x", &[]));
        // Give waiter time to pass the pre-lock check and block on conn.lock().
        std::thread::sleep(Duration::from_millis(50));
        t.quiescing.store(true, Ordering::SeqCst);
        drop(guard);
        let e = waiter.join().unwrap().unwrap_err();
        assert!(e.msg.contains("shutting down"), "{}", e.msg);
        assert_eq!(accepts.load(Ordering::SeqCst), 0, "must not connect after quiescing");
        let _ = std::fs::remove_dir_all(&dir);
    }

    // ---------- property tests ----------

    use proptest::prelude::*;

    fn noun_strategy() -> impl Strategy<Value = Noun> {
        let leaf = proptest::collection::vec(any::<u8>(), 0..48).prop_map(|v| Noun::Atom(trim(v)));
        leaf.prop_recursive(6, 64, 4, |inner| {
            (inner.clone(), inner).prop_map(|(h, t)| cell(h, t))
        })
    }

    proptest! {
        // the round-trip law: every noun survives jam -> cue byte-identically
        #[test]
        fn jam_cue_roundtrip(n in noun_strategy()) {
            prop_assert_eq!(cue(&jam(&n)).unwrap(), n);
        }

        // total on ANY byte string: a corrupt frame may error, never
        // panic, hang, overflow a shift, or overflow the stack
        #[test]
        fn cue_is_total_on_arbitrary_bytes(data in proptest::collection::vec(any::<u8>(), 0..512)) {
            let _ = cue(&data);
        }

        // a name is refused iff it carries a query metacharacter
        #[test]
        fn lick_name_guard_is_exact(name in ".*") {
            let t = LickTransport::new("/nonexistent/lattice/sock", "~zod");
            let e = t.get_bytes("/x", &[("name", &name)]).unwrap_err();
            if name.contains('&') || name.contains('=') {
                prop_assert_eq!(e.code, 400);
            } else {
                // reaches the (dead) socket: a connect error, never the guard
                prop_assert_ne!(e.code, 400);
            }
        }
    }
}
