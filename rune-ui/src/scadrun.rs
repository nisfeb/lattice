//! OpenSCAD execution, binary STL parsing, console formatting, and Save view
//! helpers.
//!
//! Execution supports two backends:
//! - The ship's OpenSCAD WebAssembly runtime (`/apps/lattice/scad/openscad.wasm`,
//!   `openscad.js`, and Liberation fonts), cached locally and executed inside a
//!   sandboxed JS/WASM host (`deno` or `node --permission`) on desktop or a Web
//!   Worker in `wasm32` builds.
//! - The machine's local `openscad` binary as an optional fast path strictly for
//!   the owner's own pages (`Trust::Own`). Remote ships' pages (`Trust::Remote`)
//!   NEVER run the unsandboxed local `openscad` binary.

#[cfg(not(target_arch = "wasm32"))]
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};
use std::time::Duration;

#[cfg(not(target_arch = "wasm32"))]
use std::io::Read;
#[cfg(not(target_arch = "wasm32"))]
use std::process::{Command, Stdio};
#[cfg(not(target_arch = "wasm32"))]
use std::time::Instant;

/// How long a render may run, as on the web.
pub const TIMEOUT: Duration = Duration::from_secs(60);
/// Past this many triangles a part is not drawn, as on the web.
pub const MAX_TRIS: usize = 1_000_000;
/// Maximum size in bytes of an exported STL or 3MF file read back from OpenSCAD.
const MAX_OUT: u64 = 64 << 20;
/// Maximum size in bytes of `result.json` read back from the WASM host subprocess.
#[cfg(not(target_arch = "wasm32"))]
const MAX_RESULT_JSON: u64 = 2 << 20;

/// Liberation font files installed alongside the ship's OpenSCAD WASM runtime.
pub const FONT_FILES: [&str; 3] = [
    "LiberationSans-Regular.ttf",
    "LiberationSans-Bold.ttf",
    "LiberationMono-Regular.ttf",
];

/// Fontconfig XML pointing OpenSCAD's WASM runtime to `/fonts`.
pub const FONTS_CONF: &str = "<?xml version=\"1.0\"?>\n<!DOCTYPE fontconfig SYSTEM \"fonts.dtd\">\n<fontconfig><dir>/fonts</dir><cachedir>/tmp/fontconfig</cachedir></fontconfig>\n";

/// Shared cancellation handle used to kill superseded OpenSCAD child processes
/// and abort in-flight include fetches.
#[derive(Clone, Default, Debug)]
pub struct Cancel(Arc<AtomicBool>);

impl Cancel {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn cancel(&self) {
        self.0.store(true, Ordering::Relaxed);
    }

    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Relaxed)
    }
}

/// Trust level of the OpenSCAD page being rendered.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Trust {
    /// Page owned by this ship or local sample. Local `openscad` is permitted as
    /// a fast path, falling back to the ship's sandboxed WASM runtime.
    Own,
    /// Page from another ship. Must NEVER execute the unsandboxed local binary;
    /// runs only inside the sandboxed WASM runtime.
    Remote,
}

/// A cached copy of the ship's OpenSCAD WASM runtime on local disk.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WasmRuntime {
    pub dir: PathBuf,
    pub js: PathBuf,
    pub wasm: PathBuf,
    pub fonts: Vec<(String, PathBuf)>,
}

/// Sandboxed JS/WASM host available on native desktop platforms to execute the
/// ship's Emscripten `openscad.js` + `openscad.wasm` bundle.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum WasmHostKind {
    Deno,
    NodePermission,
    NodeExperimentalPermission,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WasmHost {
    pub kind: WasmHostKind,
    pub exe: PathBuf,
}

/// An openscad binary on this machine: `LATTICE_OPENSCAD`, then `PATH`, then
/// common install locations. Cached once found; re-probed if previously absent.
pub fn locate() -> Option<PathBuf> {
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        static FOUND: std::sync::OnceLock<PathBuf> = std::sync::OnceLock::new();
        if let Some(p) = FOUND.get() {
            return Some(p.clone());
        }
        let named = std::env::var_os("LATTICE_OPENSCAD").map(PathBuf::from);
        let home = crate::api::home_dir();
        let fixed: &[&str] = if cfg!(target_os = "macos") {
            &["/Applications/OpenSCAD.app/Contents/MacOS/OpenSCAD", "/opt/homebrew/bin/openscad", "/usr/local/bin/openscad"]
        } else if cfg!(target_os = "windows") {
            &[r"C:\Program Files\OpenSCAD\openscad.exe", r"C:\Program Files\OpenSCAD (Nightly)\openscad.exe"]
        } else {
            &["/usr/local/bin/openscad", "/usr/bin/openscad", "/snap/bin/openscad", "/var/lib/flatpak/exports/bin/org.openscad.OpenSCAD"]
        };
        let path = named
            .into_iter()
            .chain(std::iter::once(PathBuf::from("openscad")))
            .chain(fixed.iter().map(PathBuf::from))
            .chain(home.iter().flat_map(|h| [h.join(".local/bin/openscad"), h.join("bin/openscad")]))
            .find(|p| Command::new(p).arg("--version").stdin(Stdio::null()).stdout(Stdio::null()).stderr(Stdio::null()).status().is_ok_and(|s| s.success()))?;
        let _ = FOUND.set(path.clone());
        Some(path)
    }
}

/// Probes a specific executable path to determine whether it is a supported
/// sandboxed JS/WASM host (`deno` or `node --permission`).
#[cfg(not(target_arch = "wasm32"))]
pub fn probe_wasm_host(exe: &Path) -> Option<WasmHost> {
    let name = exe.file_name().and_then(|s| s.to_str()).unwrap_or("").to_ascii_lowercase();
    if name.contains("deno") {
        let ok = Command::new(exe)
            .arg("--version")
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        return ok.then(|| WasmHost { kind: WasmHostKind::Deno, exe: exe.to_path_buf() });
    }
    for (flag, kind) in [("--permission", WasmHostKind::NodePermission), ("--experimental-permission", WasmHostKind::NodeExperimentalPermission)] {
        let ok = Command::new(exe)
            .args([flag, "-e", ""])
            .stdin(Stdio::null())
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .status()
            .is_ok_and(|s| s.success());
        if ok {
            return Some(WasmHost { kind, exe: exe.to_path_buf() });
        }
    }
    None
}

#[cfg(not(target_arch = "wasm32"))]
static WASM_HOST_CACHE: std::sync::OnceLock<Option<WasmHost>> = std::sync::OnceLock::new();

/// Returns the already-probed WASM host kind without ever spawning subprocesses.
/// Safe to call from UI view code.
pub fn cached_wasm_host_kind() -> Option<WasmHostKind> {
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        WASM_HOST_CACHE.get().and_then(|o| o.as_ref().map(|h| h.kind))
    }
}

/// Locates a sandboxed JS/WASM host (`deno` or `node --permission`) to run the
/// ship's OpenSCAD WASM bundle on desktop. Caches both hits and misses so a
/// machine without Deno/Node is never re-probed repeatedly.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn locate_wasm_host() -> Option<WasmHost> {
    #[cfg(target_arch = "wasm32")]
    {
        None
    }
    #[cfg(not(target_arch = "wasm32"))]
    {
        if let Some(named) = std::env::var_os("LATTICE_OPENSCAD_JS_HOST") {
            return probe_wasm_host(Path::new(&named));
        }
        WASM_HOST_CACHE
            .get_or_init(|| {
                let home = crate::api::home_dir();
                let mut candidates: Vec<PathBuf> = vec![PathBuf::from("deno")];
                if let Some(h) = &home {
                    candidates.push(h.join(".deno/bin/deno"));
                }
                candidates.extend([
                    PathBuf::from("/usr/local/bin/deno"),
                    PathBuf::from("/opt/homebrew/bin/deno"),
                    PathBuf::from("node"),
                    PathBuf::from("/usr/local/bin/node"),
                    PathBuf::from("/opt/homebrew/bin/node"),
                    PathBuf::from("/usr/bin/node"),
                ]);
                candidates.into_iter().find_map(|p| probe_wasm_host(&p))
            })
            .clone()
    }
}

/// Directory where the ship's OpenSCAD WASM runtime is cached on this machine.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn runtime_cache_dir() -> Option<PathBuf> {
    crate::api::config_dir().map(|d| d.join("scad-runtime"))
}

/// Loads a cached OpenSCAD WASM runtime from `dir` if `openscad.js` and a valid
/// WebAssembly binary `openscad.wasm` exist there. Reads only the 8-byte WASM
/// header rather than the entire multi-MB module.
#[cfg_attr(target_arch = "wasm32", allow(dead_code))]
pub fn load_cached_runtime(dir: &Path) -> Option<WasmRuntime> {
    let js = dir.join("openscad.js");
    let wasm = dir.join("openscad.wasm");
    if !js.is_file() || !wasm.is_file() {
        return None;
    }
    let mut head = [0u8; 8];
    let mut f = std::fs::File::open(&wasm).ok()?;
    std::io::Read::read_exact(&mut f, &mut head).ok()?;
    if &head[..4] != b"\0asm" {
        return None;
    }
    let fonts_dir = dir.join("fonts");
    let fonts = FONT_FILES
        .iter()
        .filter_map(|&name| {
            let p = fonts_dir.join(name);
            p.is_file().then(|| (name.to_owned(), p))
        })
        .collect();
    Some(WasmRuntime { dir: dir.to_path_buf(), js, wasm, fonts })
}

#[cfg(not(target_arch = "wasm32"))]
#[derive(serde::Serialize, serde::Deserialize, Default)]
struct RuntimeManifest {
    have: String,
    files: HashMap<String, String>,
}

/// Ensures the ship's OpenSCAD WASM runtime and Liberation fonts are cached in
/// `cache_dir`, fetching any missing or updated files from `conn`.
#[cfg(not(target_arch = "wasm32"))]
pub fn ensure_runtime_in(cache_dir: &Path, conn: &crate::api::Conn, status: Option<&crate::api::ScadStatus>) -> Result<WasmRuntime, String> {
    let fetched_status;
    let st = match status {
        Some(s) => s,
        None => match conn.scad_status() {
            Ok(s) => {
                fetched_status = s;
                &fetched_status
            }
            Err(e) => {
                if let Some(rt) = load_cached_runtime(cache_dir) {
                    return Ok(rt);
                }
                return Err(format!("could not check ship OpenSCAD runtime: {e}"));
            }
        },
    };
    if !st.ready() {
        if let Some(rt) = load_cached_runtime(cache_dir) {
            return Ok(rt);
        }
        return Err("the OpenSCAD WASM runtime is not installed on your ship (install it in Settings)".into());
    }
    let files = st.files.as_ref().unwrap();
    let have = st.have.as_deref().unwrap_or_default();
    let manifest_path = cache_dir.join("manifest.json");
    if let Ok(raw) = std::fs::read(&manifest_path)
        && let Ok(m) = serde_json::from_slice::<RuntimeManifest>(&raw)
            && m.have == have && m.files == *files
                && let Some(rt) = load_cached_runtime(cache_dir) {
                    return Ok(rt);
                }
    let fonts_dir = cache_dir.join("fonts");
    std::fs::create_dir_all(&fonts_dir).map_err(|e| format!("could not create runtime cache dir: {e}"))?;
    // Write package.json so Node treats openscad.js as an ES module.
    std::fs::write(cache_dir.join("package.json"), "{\"type\":\"module\"}\n").map_err(|e| format!("could not write package.json: {e}"))?;
    let wasm_bytes = conn.scad_file("openscad.wasm", files.get("openscad.wasm").map(String::as_str))?;
    if wasm_bytes.len() < 8 || &wasm_bytes[..4] != b"\0asm" {
        return Err("openscad.wasm is not a valid WebAssembly module".into());
    }
    let js_bytes = conn.scad_file("openscad.js", files.get("openscad.js").map(String::as_str))?;
    let write_atomic = |dest: &Path, data: &[u8]| -> Result<(), String> {
        static TMP_SEQ: std::sync::atomic::AtomicU64 = std::sync::atomic::AtomicU64::new(1);
        let seq = TMP_SEQ.fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        let name = dest.file_name().and_then(|s| s.to_str()).unwrap_or("file");
        let tmp = dest.with_file_name(format!(".{name}.{}.{seq}.tmp", std::process::id()));
        std::fs::write(&tmp, data).map_err(|e| format!("could not write {}: {e}", dest.display()))?;
        std::fs::rename(&tmp, dest).map_err(|e| {
            let _ = std::fs::remove_file(&tmp);
            format!("could not finalize {}: {e}", dest.display())
        })
    };
    write_atomic(&cache_dir.join("openscad.wasm"), &wasm_bytes)?;
    write_atomic(&cache_dir.join("openscad.js"), &js_bytes)?;
    for font in FONT_FILES {
        if let Some(sha) = files.get(font)
            && let Ok(bytes) = conn.scad_file(font, Some(sha.as_str())) {
                let _ = write_atomic(&fonts_dir.join(font), &bytes);
            }
    }
    let _ = write_atomic(&fonts_dir.join("fonts.conf"), FONTS_CONF.as_bytes());
    let manifest = RuntimeManifest { have: have.to_owned(), files: files.clone() };
    if let Ok(json) = serde_json::to_vec(&manifest) {
        let _ = write_atomic(&manifest_path, &json);
    }
    load_cached_runtime(cache_dir).ok_or_else(|| "OpenSCAD WASM runtime cache is incomplete".to_owned())
}

#[cfg(not(target_arch = "wasm32"))]
fn kill_and_reap(child: &mut std::process::Child) {
    #[cfg(unix)]
    {
        let pid = child.id() as i32;
        if pid > 0 {
            unsafe extern "C" {
                fn kill(pid: i32, sig: i32) -> i32;
            }
            unsafe {
                kill(-pid, 9);
            }
        }
    }
    let _ = child.kill();
    let _ = child.wait();
}

/// What a run of openscad gave: what it said, the file it wrote when it wrote one, and how long it took.
pub struct Ran {
    pub log: Vec<String>,
    pub data: Option<Vec<u8>>,
    pub ms: u128,
    pub timed_out: bool,
    pub cancelled: bool,
    pub ok: bool,
}

/// A folder of this run's own, removed when the run is over.
#[cfg(not(target_arch = "wasm32"))]
struct Scratch(PathBuf);

#[cfg(not(target_arch = "wasm32"))]
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// Waits for a spawned child process with timeout and cancellation support,
/// draining stdout/stderr without deadlocking on full pipes.
#[cfg(not(target_arch = "wasm32"))]
fn wait_child(mut child: std::process::Child, t0: Instant, timeout: Duration, cancel: &Cancel) -> (Vec<u8>, bool, bool, bool) {
    let pipe = |mut r: Box<dyn Read + Send>| {
        let (tx, rx) = std::sync::mpsc::channel();
        std::thread::spawn(move || {
            let mut v = Vec::new();
            let _ = r.by_ref().take(1 << 20).read_to_end(&mut v);
            let _ = std::io::copy(&mut r, &mut std::io::sink());
            let _ = tx.send(v);
        });
        rx
    };
    let (so, se) = (child.stdout.take().map(|p| pipe(Box::new(p))), child.stderr.take().map(|p| pipe(Box::new(p))));
    let until = t0 + timeout;
    let (mut timed_out, mut cancelled, mut ok, mut wait_err) = (false, false, false, false);
    loop {
        if cancel.is_cancelled() {
            kill_and_reap(&mut child);
            cancelled = true;
            break;
        }
        match child.try_wait() {
            Ok(Some(status)) => {
                ok = status.success();
                break;
            }
            Ok(None) if Instant::now() >= until => {
                kill_and_reap(&mut child);
                timed_out = true;
                break;
            }
            Ok(None) => std::thread::sleep(Duration::from_millis(15)),
            Err(_) => {
                kill_and_reap(&mut child);
                wait_err = true;
                break;
            }
        }
    }
    let wait_pipes = if timed_out || cancelled || wait_err { Duration::from_millis(200) } else { Duration::from_secs(5) };
    let said: Vec<u8> = [so, se]
        .into_iter()
        .flatten()
        .flat_map(|rx| rx.recv_timeout(wait_pipes).unwrap_or_default())
        .collect();
    (said, ok, timed_out, cancelled)
}

/// Runs the local `openscad` binary over a page and its includes.
#[cfg(all(test, not(target_arch = "wasm32")))]
pub fn run(exe: &Path, files: &[(String, String)], main: &str, defs: &[String], ext: &str, timeout: Duration) -> Ran {
    run_with_cancel(exe, files, main, defs, ext, timeout, &Cancel::default())
}

/// Runs the local `openscad` binary over a page and its includes, honouring `cancel`.
#[cfg(not(target_arch = "wasm32"))]
pub fn run_with_cancel(exe: &Path, files: &[(String, String)], main: &str, defs: &[String], ext: &str, timeout: Duration, cancel: &Cancel) -> Ran {
    let t0 = Instant::now();
    let fail = |why: String| Ran { log: vec![format!("ERROR: {why}")], data: None, ms: t0.elapsed().as_millis(), timed_out: false, cancelled: false, ok: false };
    if cancel.is_cancelled() {
        return Ran { log: Vec::new(), data: None, ms: 0, timed_out: false, cancelled: true, ok: false };
    }
    let dir = match crate::api::make_temp_dir("lattice-scad") {
        Ok(d) => Scratch(d),
        Err(e) => return fail(format!("could not make a temporary folder: {e}")),
    };
    for (name, text) in files {
        // a name is one this code made, from /w/ down: anything else is not written
        let rel = name.trim_start_matches('/');
        if !name.starts_with(crate::scad::ROOT) || rel.split('/').any(|p| p == ".." || p.is_empty()) {
            continue;
        }
        let at = dir.0.join(rel);
        if let Err(e) = at.parent().map_or(Ok(()), std::fs::create_dir_all).and_then(|()| std::fs::write(&at, text)) {
            return fail(format!("could not write the part's files: {e}"));
        }
    }
    let out = dir.0.join(format!("out.{ext}"));
    let mut cmd = Command::new(exe);
    cmd.arg(dir.0.join(main.trim_start_matches('/'))).arg("-o").arg(&out).args(["--export-format", if ext == "stl" { "binstl" } else { ext }]);
    for d in defs {
        cmd.args(["-D", d]);
    }
    cmd.env_remove("OPENSCADPATH").current_dir(&dir.0).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return fail(format!("could not run openscad: {e}")),
    };
    let (said, mut ok, timed_out, cancelled) = wait_child(child, t0, timeout, cancel);
    // the folder is this run's own: a line that names a file reads from /w/, as on the web
    let here = dir.0.to_string_lossy().into_owned();
    let mut log: Vec<String> = String::from_utf8_lossy(&said).lines().map(|l| l.replace(&here, "")).collect();
    if timed_out {
        log.push(format!("stopped after {} s", timeout.as_secs()));
    }
    let data = if ok && !timed_out && !cancelled {
        match std::fs::metadata(&out) {
            Ok(m) if m.len() > MAX_OUT => {
                log.push(format!("ERROR: the part file is over {} MB and was not read", MAX_OUT >> 20));
                ok = false;
                None
            }
            Ok(_) => std::fs::read(&out).ok(),
            Err(_) => None,
        }
    } else {
        None
    };
    Ran { log, data, ms: t0.elapsed().as_millis(), timed_out, cancelled, ok }
}

/// Sandboxed JS/WASM host script run inside `deno` or `node --permission`.
/// Mounts virtual `/w/...` files and `/fonts/*` into Emscripten's in-memory FS
/// and invokes `OpenSCAD.callMain(args)`.
#[cfg(not(target_arch = "wasm32"))]
const WASM_HOST_MJS: &str = r#"
import { readFileSync, writeFileSync, existsSync } from "node:fs";
import { join } from "node:path";
import { pathToFileURL } from "node:url";

const rtDir = process.argv[2];
const workDir = process.argv[3];
const job = JSON.parse(readFileSync(join(workDir, "job.json"), "utf8"));
const log = [];
const MAX_LOG_LINES = 2000;
const MAX_LOG_CHARS = 256 * 1024;
let logChars = 0;
let logTruncated = false;
const pushLog = (s) => {
  const line = String(s);
  if (logTruncated) return;
  if (log.length >= MAX_LOG_LINES || logChars + line.length > MAX_LOG_CHARS) {
    logTruncated = true;
    log.push("WARNING: console output truncated");
    return;
  }
  log.push(line);
  logChars += line.length;
};
let rc = 0;
let fatal = false;

try {
  const jsUrl = pathToFileURL(join(rtDir, "openscad.js")).href;
  const wasmBytes = readFileSync(join(rtDir, "openscad.wasm"));
  const mod = await WebAssembly.compile(wasmBytes);
  const OpenSCAD = (await import(jsUrl)).default;
  const hasFonts = Array.isArray(job.fonts) && job.fonts.length > 0;
  const inst = await OpenSCAD({
    noInitialRun: true,
    preRun: [(M) => { if (hasFonts && M.ENV) M.ENV.FONTCONFIG_FILE = "/fonts/fonts.conf"; }],
    print: pushLog,
    printErr: pushLog,
    instantiateWasm: (imports, done) => {
      WebAssembly.instantiate(mod, imports).then((i) => done(i, mod), (x) => {
        pushLog("ERROR: the OpenSCAD runtime failed: " + ((x && x.message) || x));
        fatal = true;
        try { writeFileSync(join(workDir, "result.json"), JSON.stringify({ rc: -1, fatal: true, wrote: false, log })); } catch {}
        process.exit(1);
      });
      return {};
    },
  });
  const mkdirp = (p) => {
    const parts = p.split("/").filter(Boolean);
    let d = "";
    for (const s of parts.slice(0, -1)) {
      d += "/" + s;
      try { inst.FS.mkdir(d); } catch {}
    }
  };
  if (hasFonts) {
    mkdirp("/fonts/fonts.conf");
    inst.FS.writeFile("/fonts/fonts.conf", job.fontsConf);
    for (const fontName of job.fonts) {
      const fp = join(rtDir, "fonts", fontName);
      if (existsSync(fp)) {
        inst.FS.writeFile("/fonts/" + fontName, new Uint8Array(readFileSync(fp)));
      }
    }
  }
  for (const [p, text] of job.files) {
    mkdirp(p);
    try { inst.FS.writeFile(p, text); }
    catch (x) { log.push("WARNING: could not write " + p + " for OpenSCAD: " + ((x && x.message) || x)); }
  }
  try {
    rc = inst.callMain(job.args);
    if (typeof rc !== "number") rc = 0;
  } catch (x) {
    rc = typeof x === "number" ? x : (x && typeof x.status === "number" ? x.status : 1);
    if (!(x && x.name === "ExitStatus")) {
      fatal = true;
      log.push("ERROR: OpenSCAD stopped: " + ((x && x.message) || x));
    }
  }
  let wrote = false;
  try {
    const data = inst.FS.readFile(job.out);
    if (data && data.byteLength <= job.maxOut) {
      writeFileSync(join(workDir, job.outFile), data);
      wrote = true;
    } else if (data) {
      log.push("ERROR: the part file is over " + (job.maxOut >> 20) + " MB and was not read");
      rc = 1;
    }
  } catch {}
  writeFileSync(join(workDir, "result.json"), JSON.stringify({ rc, fatal, wrote, log }));
} catch (x) {
  log.push("ERROR: the OpenSCAD runtime failed: " + ((x && x.message) || x));
  writeFileSync(join(workDir, "result.json"), JSON.stringify({ rc: -1, fatal: true, wrote: false, log }));
}
"#;

/// Executes OpenSCAD via the cached ship WASM runtime inside a sandboxed
/// `deno` or `node --permission` subprocess, honouring `timeout` and `cancel`.
#[cfg(not(target_arch = "wasm32"))]
#[allow(clippy::too_many_arguments)]
pub fn run_wasm_with_cancel(host: &WasmHost, rt: &WasmRuntime, files: &[(String, String)], main: &str, defs: &[String], ext: &str, timeout: Duration, cancel: &Cancel) -> Ran {
    let t0 = Instant::now();
    let fail = |why: String| Ran { log: vec![format!("ERROR: {why}")], data: None, ms: t0.elapsed().as_millis(), timed_out: false, cancelled: false, ok: false };
    if cancel.is_cancelled() {
        return Ran { log: Vec::new(), data: None, ms: 0, timed_out: false, cancelled: true, ok: false };
    }
    let dir = match crate::api::make_temp_dir("lattice-scad-wasm") {
        Ok(d) => Scratch(d),
        Err(e) => return fail(format!("could not make a temporary folder: {e}")),
    };
    let out_virtual = format!("/out.{ext}");
    let out_file = format!("out.{ext}");
    let mut args = vec![main.to_owned(), "-o".to_owned(), out_virtual.clone(), "--export-format".to_owned(), if ext == "stl" { "binstl".to_owned() } else { ext.to_owned() }];
    for d in defs {
        args.push("-D".to_owned());
        args.push(d.clone());
    }
    let font_names: Vec<&str> = rt.fonts.iter().map(|(n, _)| n.as_str()).collect();
    let job = serde_json::json!({
        "files": files,
        "args": args,
        "out": out_virtual,
        "outFile": out_file,
        "fonts": font_names,
        "fontsConf": FONTS_CONF,
        "maxOut": MAX_OUT,
    });
    let host_js = dir.0.join("host.mjs");
    if let Err(e) = std::fs::write(dir.0.join("job.json"), job.to_string()).and_then(|()| std::fs::write(&host_js, WASM_HOST_MJS)) {
        return fail(format!("could not prepare OpenSCAD WASM job: {e}"));
    }
    let strip_verbatim = |p: PathBuf| -> PathBuf {
        #[cfg(windows)]
        {
            let s = p.to_string_lossy();
            if let Some(rest) = s.strip_prefix(r"\\?\") {
                return PathBuf::from(rest);
            }
        }
        p
    };
    let rt_canon = strip_verbatim(std::fs::canonicalize(&rt.dir).unwrap_or_else(|_| rt.dir.clone()));
    let work_canon = strip_verbatim(std::fs::canonicalize(&dir.0).unwrap_or_else(|_| dir.0.clone()));
    let mut cmd = Command::new(&host.exe);
    match host.kind {
        WasmHostKind::Deno => {
            let rt_s = rt_canon.to_string_lossy();
            let work_s = work_canon.to_string_lossy();
            let allow_write = format!("--allow-write={work_s}");
            cmd.args(["run", "--no-prompt", "--no-remote", "--no-npm", "--cached-only"]);
            if !rt_s.contains(',') && !work_s.contains(',') {
                cmd.arg(format!("--allow-read={rt_s},{work_s}"));
            } else {
                cmd.arg(format!("--allow-read={rt_s}")).arg(format!("--allow-read={work_s}"));
            }
            cmd.arg(&allow_write).arg(&host_js).arg(&rt_canon).arg(&work_canon);
        }
        WasmHostKind::NodePermission | WasmHostKind::NodeExperimentalPermission => {
            let perm_flag = if host.kind == WasmHostKind::NodePermission { "--permission" } else { "--experimental-permission" };
            let allow_rt = format!("--allow-fs-read={}", rt_canon.display());
            let allow_work_r = format!("--allow-fs-read={}", work_canon.display());
            let allow_work_w = format!("--allow-fs-write={}", work_canon.display());
            cmd.args([perm_flag, &allow_rt, &allow_work_r, &allow_work_w])
                .arg(&host_js)
                .arg(&rt_canon)
                .arg(&work_canon);
        }
    }
    cmd.env_remove("OPENSCADPATH").current_dir(&work_canon).stdin(Stdio::null()).stdout(Stdio::piped()).stderr(Stdio::piped());
    #[cfg(unix)]
    {
        use std::os::unix::process::CommandExt;
        cmd.process_group(0);
    }
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => return fail(format!("could not start sandboxed WASM host: {e}")),
    };
    let (said, proc_ok, timed_out, cancelled) = wait_child(child, t0, timeout, cancel);
    if cancelled {
        return Ran { log: Vec::new(), data: None, ms: t0.elapsed().as_millis(), timed_out: false, cancelled: true, ok: false };
    }
    if timed_out {
        let mut log: Vec<String> = String::from_utf8_lossy(&said).lines().map(String::from).collect();
        log.push(format!("stopped after {} s", timeout.as_secs()));
        return Ran { log, data: None, ms: t0.elapsed().as_millis(), timed_out: true, cancelled: false, ok: false };
    }
    #[derive(serde::Deserialize)]
    struct WasmResult {
        rc: i32,
        fatal: bool,
        wrote: bool,
        log: Vec<String>,
    }
    let res_path = work_canon.join("result.json");
    let parsed = std::fs::File::open(&res_path).ok().and_then(|f| {
        let mut buf = Vec::new();
        f.take(MAX_RESULT_JSON + 1).read_to_end(&mut buf).ok()?;
        if buf.len() as u64 > MAX_RESULT_JSON {
            return None;
        }
        serde_json::from_slice::<WasmResult>(&buf).ok()
    });
    let Some(res) = parsed else {
        let mut log: Vec<String> = String::from_utf8_lossy(&said).lines().map(String::from).collect();
        if log.is_empty() {
            log.push("ERROR: the OpenSCAD WASM host exited without a result".into());
        }
        return Ran { log, data: None, ms: t0.elapsed().as_millis(), timed_out: false, cancelled: false, ok: false };
    };
    let ok = proc_ok && !res.fatal && res.rc == 0 && res.wrote;
    let out_path = work_canon.join(&out_file);
    let data = if ok {
        match std::fs::metadata(&out_path) {
            Ok(m) if m.len() <= MAX_OUT => std::fs::read(&out_path).ok(),
            _ => None,
        }
    } else {
        None
    };
    Ran { log: res.log, data, ms: t0.elapsed().as_millis(), timed_out: false, cancelled: false, ok }
}

/// Web Worker source for running the ship's OpenSCAD WASM runtime in browser
/// (`wasm32`) builds, matching `ui-src/scad/runner.js`.
#[cfg(any(target_arch = "wasm32", test))]
pub const WEB_WORKER_JS: &str = r#"
const log = [];
const MAX_LOG_LINES = 2000;
const MAX_LOG_CHARS = 256 * 1024;
let logChars = 0;
let logTruncated = false;
const pushLog = (s) => {
  const line = String(s);
  if (logTruncated) return;
  if (log.length >= MAX_LOG_LINES || logChars + line.length > MAX_LOG_CHARS) {
    logTruncated = true;
    log.push('WARNING: console output truncated');
    return;
  }
  log.push(line);
  logChars += line.length;
};
self.onmessage = async (e) => {
  const { glue, mod, files, args, out } = e.data;
  try {
    const OpenSCAD = (await import(glue)).default;
    const inst = await OpenSCAD({
      noInitialRun: true,
      preRun: [(M) => { if (files.some(([p]) => p === '/fonts/fonts.conf')) M.ENV.FONTCONFIG_FILE = '/fonts/fonts.conf'; }],
      print: pushLog,
      printErr: pushLog,
      instantiateWasm: (imports, done) => {
        WebAssembly.instantiate(mod, imports).then((i) => done(i, mod), (x) => {
          pushLog('ERROR: the OpenSCAD runtime failed: ' + ((x && x.message) || x));
          self.postMessage({ rc: -1, log, data: null, error: true });
        });
        return {};
      },
    });
    for (const [p, t] of files) {
      const parts = p.split('/').filter(Boolean);
      let d = '';
      for (const s of parts.slice(0, -1)) {
        d += '/' + s;
        try { inst.FS.mkdir(d); } catch {}
      }
      try { inst.FS.writeFile(p, t); }
      catch (x) { log.push('WARNING: could not write ' + p + ' for OpenSCAD: ' + ((x && x.message) || x)); }
    }
    let rc = 0, error = false;
    try { rc = inst.callMain(args); }
    catch (x) {
      rc = typeof x === 'number' ? x : (x && typeof x.status === 'number' ? x.status : 1);
      if (!(x && x.name === 'ExitStatus')) { error = true; log.push('ERROR: OpenSCAD stopped: ' + ((x && x.message) || x)); }
    }
    let data = null;
    try { data = inst.FS.readFile(out); } catch {}
    self.postMessage({ rc, log, data, error }, data ? [data.buffer] : []);
  } catch (x) {
    log.push('ERROR: the OpenSCAD runtime failed: ' + ((x && x.message) || x));
    self.postMessage({ rc: -1, log, data: null, error: true });
  }
};
"#;

/// Browser (`wasm32`) bridge that dispatches an OpenSCAD WASM render inside a
/// Web Worker over `/apps/lattice/scad/openscad.wasm`, `openscad.js`, and
/// Liberation fonts. Polls `cancel` every 50 ms so superseded renders terminate
/// their Worker and release the JSPI task fiber immediately.
#[cfg(target_arch = "wasm32")]
#[allow(clippy::too_many_arguments, clippy::type_complexity)]
pub fn run_web_worker(
    wasm_url: &str,
    js_url: &str,
    font_urls: &[(String, String)],
    files: &[(String, String)],
    args: &[String],
    out: &str,
    timeout_ms: u32,
    cancel: &Cancel,
) -> Result<(js_sys::Promise, wasm_bindgen::closure::Closure<dyn Fn() -> bool>), String> {
    let cancel_cl = cancel.clone();
    let is_cancelled = wasm_bindgen::closure::Closure::wrap(Box::new(move || cancel_cl.is_cancelled()) as Box<dyn Fn() -> bool>);
    let bridge = js_sys::Function::new_with_args(
        "workerSrc, wasmUrl, jsUrl, fontsConf, fontUrls, files, args, out, timeoutMs, isCancelled",
        r#"
        return (async () => {
          const checkCancel = () => { try { return Boolean(isCancelled && isCancelled()); } catch { return false; } };
          if (checkCancel()) return { rc: -1, log: [], data: null, cancelled: true, error: false, ms: 0 };
          const get = async (u) => {
            let c = null;
            try { c = await caches.open('lattice-scad'); const h = await c.match(u); if (h) return h; } catch {}
            const ctrl = typeof AbortController === 'function' ? new AbortController() : null;
            const fetchTm = ctrl ? setTimeout(() => ctrl.abort(), 30000) : null;
            const r = await fetch(u, ctrl ? { credentials: 'same-origin', signal: ctrl.signal } : { credentials: 'same-origin' })
              .finally(() => { if (fetchTm) clearTimeout(fetchTm); });
            if (c && r.ok && /immutable/.test(r.headers.get('cache-control') || '')) {
              const b = await r.arrayBuffer();
              const copy = () => new Response(b, { headers: { 'content-type': r.headers.get('content-type') || '' } });
              c.put(u, copy()).catch(() => {});
              return copy();
            }
            return r;
          };
          const [rw, rj] = await Promise.all([get(wasmUrl), get(jsUrl)]);
          if (checkCancel()) return { rc: -1, log: [], data: null, cancelled: true, error: false, ms: 0 };
          if (!rw.ok) throw new Error('openscad.wasm answered ' + rw.status);
          if (!rj.ok) throw new Error('openscad.js answered ' + rj.status);
          const mod = await WebAssembly.compile(await rw.arrayBuffer());
          const glue = URL.createObjectURL(new Blob([await rj.text()], { type: 'text/javascript' }));
          const ff = [];
          for (const [n, u] of fontUrls) {
            if (checkCancel()) { URL.revokeObjectURL(glue); return { rc: -1, log: [], data: null, cancelled: true, error: false, ms: 0 }; }
            try { const r = await get(u); if (r.ok) ff.push(['/fonts/' + n, new Uint8Array(await r.arrayBuffer())]); } catch {}
          }
          if (ff.length) ff.push(['/fonts/fonts.conf', fontsConf]);
          const wurl = URL.createObjectURL(new Blob([workerSrc], { type: 'text/javascript' }));
          return await new Promise((resolve) => {
            const w = new Worker(wurl, { type: 'module' });
            const t0 = performance.now();
            let settled = false;
            const finish = (res) => {
              if (settled) return;
              settled = true;
              clearTimeout(tm);
              clearInterval(pollCancel);
              w.terminate();
              URL.revokeObjectURL(glue);
              URL.revokeObjectURL(wurl);
              resolve({ ms: Math.round(performance.now() - t0), ...res });
            };
            const tm = setTimeout(() => finish({ rc: -1, log: ['stopped after ' + Math.round(timeoutMs / 1000) + ' s'], data: null, timed_out: true, error: false }), timeoutMs);
            const pollCancel = setInterval(() => {
              if (checkCancel()) finish({ rc: -1, log: [], data: null, cancelled: true, error: false });
            }, 50);
            w.onmessage = (e) => finish(e.data);
            w.onerror = (e) => finish({ rc: -1, log: ['ERROR: worker failed: ' + (e.message || 'unknown')], data: null, error: true });
            w.postMessage({ glue, mod, files: ff.concat(files), args, out });
          });
        })();
        "#,
    );
    let to_js = |v: &serde_json::Value| js_sys::JSON::parse(&v.to_string()).map_err(|_| "JSON encode failed".to_owned());
    let fonts_js = to_js(&serde_json::json!(font_urls))?;
    let files_js = to_js(&serde_json::json!(files))?;
    let args_js = to_js(&serde_json::json!(args))?;
    let call_args = js_sys::Array::new();
    for v in [
        wasm_bindgen::JsValue::from_str(WEB_WORKER_JS),
        wasm_bindgen::JsValue::from_str(wasm_url),
        wasm_bindgen::JsValue::from_str(js_url),
        wasm_bindgen::JsValue::from_str(FONTS_CONF),
        fonts_js,
        files_js,
        args_js,
        wasm_bindgen::JsValue::from_str(out),
        wasm_bindgen::JsValue::from_f64(f64::from(timeout_ms)),
        is_cancelled.as_ref().clone(),
    ] {
        call_args.push(&v);
    }
    let val = bridge.apply(&wasm_bindgen::JsValue::NULL, &call_args).map_err(|_| "failed to start OpenSCAD worker".to_owned())?;
    Ok((js_sys::Promise::from(val), is_cancelled))
}

/// A part as triangles: nine numbers a triangle, and the box it fills.
#[derive(Clone, Debug, PartialEq)]
pub struct Mesh {
    pub tris: usize,
    pub pos: Vec<f32>,
    pub min: [f32; 3],
    pub max: [f32; 3],
}

/// A number with its thousands apart, as the web client writes a count.
pub fn grouped(n: usize) -> String {
    let s = n.to_string();
    s.as_bytes().rchunks(3).rev().map(|c| std::str::from_utf8(c).unwrap_or("")).collect::<Vec<_>>().join(",")
}

/// OpenSCAD's binary STL: an 80 byte header, a count, then 50 bytes a
/// triangle. The normal in the file is not read: a zero one is legal.
pub fn parse_stl(b: &[u8]) -> Result<Mesh, String> {
    if b.len() < 84 {
        return Err("the STL is too short".into());
    }
    let n = u32::from_le_bytes([b[80], b[81], b[82], b[83]]) as usize;
    if n > MAX_TRIS {
        return Err(format!("the part has {} triangles, more than the viewer draws ({})", grouped(n), grouped(MAX_TRIS)));
    }
    if 84 + n * 50 > b.len() {
        return Err("the STL is cut short".into());
    }
    let mut pos = Vec::with_capacity(n * 9);
    let (mut min, mut max, mut wild) = ([f32::INFINITY; 3], [f32::NEG_INFINITY; 3], false);
    for t in 0..n {
        let o = 84 + t * 50 + 12;
        for k in 0..9 {
            let v = f32::from_le_bytes([b[o + k * 4], b[o + k * 4 + 1], b[o + k * 4 + 2], b[o + k * 4 + 3]]);
            // a corner past any size a part is made at is as wild as one that is no number: its span would overflow
            wild |= !v.is_finite() || v.abs() > 1e12;
            min[k % 3] = min[k % 3].min(v);
            max[k % 3] = max[k % 3].max(v);
            pos.push(v);
        }
    }
    // cube(1e39) is past what these numbers hold: a part with no bounds is not drawn
    if wild {
        return Err("the part has no size the viewer can draw: a corner is not a finite number".into());
    }
    if n == 0 {
        return Ok(Mesh { tris: 0, pos, min: [0.0; 3], max: [0.0; 3] });
    }
    Ok(Mesh { tris: n, pos, min, max })
}

/// A length in millimetres as the web client writes it: one decimal from a hundred up, two below, with no trailing zeros.
pub fn mm(v: f32) -> String {
    let s = if v.abs() >= 100.0 { format!("{v:.1}") } else { format!("{v:.2}") };
    s.trim_end_matches('0').trim_end_matches('.').to_owned()
}

/// How big a part is and how many triangles it has, as the web client says it.
pub fn dims(m: &Mesh) -> String {
    if m.tris == 0 {
        return "empty".into();
    }
    format!("{} \u{d7} {} \u{d7} {} mm \u{b7} {} triangles", mm(m.max[0] - m.min[0]), mm(m.max[1] - m.min[1]), mm(m.max[2] - m.min[2]), grouped(m.tris))
}

/// How a line of the console reads.
#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Level {
    Plain,
    Warning,
    Error,
}

/// The console's lines: the resolver's notes as warnings, then what
/// openscad said, each marked an error or a warning by how it starts.
/// The second answer is the console's heading, with its count.
pub fn console(log: &[String], notes: &[String]) -> (Vec<(Level, String)>, String) {
    let lines: Vec<(Level, String)> = notes
        .iter()
        .map(|n| format!("WARNING: {n}"))
        .chain(log.iter().cloned())
        .filter(|s| !s.starts_with("Could not initialize localization"))
        .map(|s| (if s.starts_with("ERROR") { Level::Error } else if s.starts_with("WARNING") { Level::Warning } else { Level::Plain }, s))
        .collect();
    let count = |l: Level| lines.iter().filter(|(x, _)| *x == l).count();
    let (errs, warns) = (count(Level::Error), count(Level::Warning));
    let head = match (errs, warns) {
        (0, 0) => "Console".to_owned(),
        (0, w) => format!("Console ({w} warning{})", if w > 1 { "s" } else { "" }),
        (e, _) => format!("Console ({e} error{})", if e > 1 { "s" } else { "" }),
    };
    (lines, head)
}

/// Extracts a 1-based line number in `main_file` from an OpenSCAD console line
/// (mirroring `ui-src/scad/view.js::showLog`, plus resolver notes of the form
/// `line N of <page>:` when `<page>` is the open page). Returns `None` when the
/// message names a different included file/page or holds no file-scoped line number.
pub fn console_line(line: &str, main_file: &str) -> Option<usize> {
    let parse_num = |s: &str| -> Option<usize> {
        let digits: String = s.chars().take_while(|c| c.is_ascii_digit()).collect();
        if digits.is_empty() {
            return None;
        }
        let rest = &s[digits.len()..];
        if !rest.is_empty() && rest.chars().next().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_') {
            return None;
        }
        digits.parse::<usize>().ok().filter(|&n| n >= 1)
    };
    let main_rel = main_file.strip_prefix(crate::scad::ROOT).unwrap_or(main_file.trim_start_matches('/'));
    if let Some(pos) = line.find("in file ") {
        let after = &line[pos + "in file ".len()..];
        let (file_raw, rest) = after.split_once(", line ")?;
        let file = file_raw.trim().trim_matches('"');
        let file_rel = file.strip_prefix(crate::scad::ROOT).unwrap_or(file.trim_start_matches('/'));
        let matches_main = file == main_file
            || file_rel == main_rel
            || main_file.rsplit('/').next().is_some_and(|base| !base.is_empty() && file == base);
        return matches_main.then(|| parse_num(rest)).flatten();
    }
    // Resolver notes from `scad::collect` look like `WARNING: line 3 of parts/box: ...`.
    let main_page = main_rel.strip_suffix(".scad").unwrap_or(main_rel);
    if !main_page.is_empty() {
        let mut rest = line;
        while let Some(pos) = rest.find("line ") {
            let ok_before = pos == 0 || rest[..pos].chars().next_back().is_some_and(|c| !c.is_ascii_alphanumeric() && c != '_');
            let after = &rest[pos + "line ".len()..];
            if ok_before
                && let Some((num_part, page_rest)) = after.split_once(" of ")
                    && let Some(n) = parse_num(num_part) {
                        let page = page_rest.split_once(':').map_or(page_rest, |(p, _)| p).trim();
                        if page == main_page {
                            return Some(n);
                        }
                    }
            rest = after;
        }
    }
    None
}

/// A page drawn: what the status line says and whether that is bad
/// news, the console, the part when there is one, its STL, and the
/// included page names resolved during the run.
pub struct Drawn {
    pub status: String,
    pub bad: bool,
    pub lines: Vec<(Level, String)>,
    pub head: String,
    pub mesh: Option<Mesh>,
    pub stl: Option<Vec<u8>>,
    pub cancelled: bool,
    pub included: Vec<String>,
}

/// Options controlling an OpenSCAD render or export.
pub struct RunOpts<'a> {
    pub trust: Trust,
    pub defs: &'a [String],
    pub cancel: &'a Cancel,
    pub conn: Option<&'a crate::api::Conn>,
    pub status: Option<&'a crate::api::ScadStatus>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub wasm_runtime: Option<&'a WasmRuntime>,
    #[cfg_attr(target_arch = "wasm32", allow(dead_code))]
    pub wasm_host: Option<&'a WasmHost>,
    pub timeout: Duration,
}

#[cfg(test)]
impl<'a> RunOpts<'a> {
    pub fn own(defs: &'a [String], cancel: &'a Cancel) -> Self {
        Self {
            trust: Trust::Own,
            defs,
            cancel,
            conn: None,
            status: None,
            wasm_runtime: None,
            wasm_host: None,
            timeout: TIMEOUT,
        }
    }
}

/// Resolves which execution backend to use for `trust` and runs OpenSCAD.
#[cfg(not(target_arch = "wasm32"))]
fn execute_backend(files: &[(String, String)], main: &str, ext: &str, opts: &RunOpts<'_>) -> Result<Ran, String> {
    // Own pages may use the local openscad binary as an optional fast path when no
    // explicit WASM runtime override was passed. Remote pages NEVER run the local binary.
    if opts.trust == Trust::Own && opts.wasm_runtime.is_none()
        && let Some(exe) = locate() {
            return Ok(run_with_cancel(&exe, files, main, opts.defs, ext, opts.timeout, opts.cancel));
        }
    // Try the ship's OpenSCAD WASM runtime inside a sandboxed host.
    let owned_rt;
    let mut rt_err: Option<String> = None;
    let rt = match opts.wasm_runtime {
        Some(r) => Some(r),
        None => {
            let loaded = if let (Some(dir), Some(conn)) = (runtime_cache_dir(), opts.conn) {
                match ensure_runtime_in(&dir, conn, opts.status) {
                    Ok(rt) => Some(rt),
                    Err(e) => {
                        rt_err = Some(e);
                        None
                    }
                }
            } else {
                runtime_cache_dir().and_then(|d| load_cached_runtime(&d))
            };
            owned_rt = loaded;
            owned_rt.as_ref()
        }
    };
    let owned_host;
    let host = match opts.wasm_host {
        Some(h) => Some(h),
        None => {
            owned_host = locate_wasm_host();
            owned_host.as_ref()
        }
    };
    match (rt, host) {
        (Some(rt), Some(host)) => Ok(run_wasm_with_cancel(host, rt, files, main, opts.defs, ext, opts.timeout, opts.cancel)),
        (None, _) if rt_err.is_some() => Err(rt_err.unwrap()),
        (None, _) if opts.trust == Trust::Remote => Err("Drawing another ship's OpenSCAD page requires the ship's sandboxed OpenSCAD WASM runtime (install it in Settings). The local OpenSCAD binary is never run on remote pages.".into()),
        (_, None) if opts.trust == Trust::Remote => Err("Drawing another ship's OpenSCAD page requires a sandboxed WASM host (deno or node 20+ with --permission). The local OpenSCAD binary is never run on remote pages.".into()),
        (None, _) => Err("Drawing a part needs OpenSCAD (openscad.org) or the ship's OpenSCAD WASM runtime (install it in Settings).".into()),
        (_, None) => Err("Running the ship's OpenSCAD WASM runtime on desktop requires deno or node 20+ (or install OpenSCAD locally from openscad.org).".into()),
    }
}

#[cfg(target_arch = "wasm32")]
fn execute_backend(files: &[(String, String)], main: &str, ext: &str, opts: &RunOpts<'_>) -> Result<Ran, String> {
    if opts.cancel.is_cancelled() {
        return Ok(Ran { log: Vec::new(), data: None, ms: 0, timed_out: false, cancelled: true, ok: false });
    }
    if !rune::task::can_wait() {
        return Err("OpenSCAD Web Worker requires an active JSPI task fiber".into());
    }
    if let Some(st) = opts.status
        && !st.ready() {
            return Err("the OpenSCAD WASM runtime is not installed on your ship (install it in Settings)".into());
        }
    let hash_of = |name: &str| opts.status.and_then(|s| s.files.as_ref()).and_then(|f| f.get(name)).map(String::as_str);
    let url_of = |name: &str| -> String {
        if let Some(c) = opts.conn {
            c.scad_file_url(name, hash_of(name))
        } else {
            format!("/apps/lattice/scad/{name}")
        }
    };
    let wasm_url = url_of("openscad.wasm");
    let js_url = url_of("openscad.js");
    let font_urls: Vec<(String, String)> = FONT_FILES
        .iter()
        .filter(|&&n| opts.status.and_then(|s| s.files.as_ref()).is_none_or(|f| f.contains_key(n)))
        .map(|&n| (n.to_owned(), url_of(n)))
        .collect();
    let out_virtual = format!("/out.{ext}");
    let mut args = vec![
        main.to_owned(),
        "-o".to_owned(),
        out_virtual.clone(),
        "--export-format".to_owned(),
        if ext == "stl" { "binstl".to_owned() } else { ext.to_owned() },
    ];
    for d in opts.defs {
        args.push("-D".to_owned());
        args.push(d.clone());
    }
    let timeout_ms = opts.timeout.as_millis().min(u32::MAX as u128) as u32;
    let (promise, _cancel_guard) = run_web_worker(&wasm_url, &js_url, &font_urls, files, &args, &out_virtual, timeout_ms, opts.cancel)?;
    let val = rune::task::wait(&promise)
        .ok_or_else(|| "OpenSCAD Web Worker suspended outside fiber".to_owned())?
        .map_err(|e| e.as_string().unwrap_or_else(|| "OpenSCAD Web Worker failed".to_owned()))?;
    let get = |k: &str| js_sys::Reflect::get(&val, &wasm_bindgen::JsValue::from_str(k)).unwrap_or(wasm_bindgen::JsValue::UNDEFINED);
    if opts.cancel.is_cancelled() || get("cancelled").as_bool().unwrap_or(false) {
        return Ok(Ran { log: Vec::new(), data: None, ms: 0, timed_out: false, cancelled: true, ok: false });
    }
    let rc = get("rc").as_f64().unwrap_or(-1.0) as i32;
    let ms = get("ms").as_f64().unwrap_or(0.0).max(0.0) as u128;
    let timed_out = get("timed_out").as_bool().unwrap_or(false);
    let err_flag = get("error").as_bool().unwrap_or(false);
    let mut log = Vec::new();
    let log_val = get("log");
    if js_sys::Array::is_array(&log_val) {
        let arr = js_sys::Array::from(&log_val);
        for i in 0..arr.length() {
            if let Some(s) = arr.get(i).as_string() {
                log.push(s);
            }
        }
    }
    let data_val = get("data");
    let data = if !data_val.is_null() && !data_val.is_undefined() {
        let bytes = js_sys::Uint8Array::new(&data_val);
        if u64::from(bytes.byte_length()) <= MAX_OUT {
            Some(bytes.to_vec())
        } else {
            log.push(format!("ERROR: the part file is over {} MB and was not read", MAX_OUT >> 20));
            None
        }
    } else {
        None
    };
    let ok = !timed_out && !err_flag && rc == 0 && data.is_some();
    Ok(Ran { log, data, ms, timed_out, cancelled: false, ok })
}

/// Draws a page with explicit trust, `-D` defines, cancellation, and WASM runtime support.
pub fn draw_with(name: &str, text: &str, mut read: impl FnMut(&str) -> Option<String>, opts: &RunOpts<'_>) -> Drawn {
    let none = |status: String, bad: bool, lines, head, cancelled, included| Drawn { status, bad, lines, head, mesh: None, stl: None, cancelled, included };
    if opts.cancel.is_cancelled() {
        return none(String::new(), false, Vec::new(), "Console".into(), true, Vec::new());
    }
    let cancel = opts.cancel;
    let (main, files, notes, included) = crate::scad::collect_tracked(name, text, |p| {
        if cancel.is_cancelled() {
            return None;
        }
        read(p)
    });
    if cancel.is_cancelled() {
        return none(String::new(), false, Vec::new(), "Console".into(), true, included);
    }
    let ran = match execute_backend(&files, &main, "stl", opts) {
        Ok(r) => r,
        Err(msg) => return none(msg, opts.trust == Trust::Remote, Vec::new(), "Console".into(), false, included),
    };
    if ran.cancelled {
        return none(String::new(), false, Vec::new(), "Console".into(), true, included);
    }
    let (lines, head) = console(&ran.log, &notes);
    let errs = lines.iter().any(|(l, _)| *l == Level::Error);
    if ran.timed_out {
        return none(format!("stopped: the render ran past {} s", opts.timeout.as_secs()), true, lines, head, false, included);
    }
    let Some(data) = ran.data.filter(|_| ran.ok) else {
        return none(if errs { "OpenSCAD reported an error, see the console".into() } else { "no part: the model made nothing to draw".into() }, true, lines, head, false, included);
    };
    match parse_stl(&data) {
        Err(why) => none(why, true, lines, head, false, included),
        Ok(mesh) => Drawn { status: format!("rendered in {:.1} s \u{b7} {}", ran.ms as f64 / 1000.0, dims(&mesh)), bad: false, lines, head, mesh: Some(mesh), stl: Some(data), cancelled: false, included },
    }
}

/// Draws a page: its includes gathered, openscad run, the STL read. `read` answers an included page's text.
#[cfg(test)]
pub fn draw(name: &str, text: &str, read: impl FnMut(&str) -> Option<String>) -> Drawn {
    let cancel = Cancel::default();
    let opts = RunOpts::own(&[], &cancel);
    draw_with(name, text, read, &opts)
}

/// Exports a page as `3mf` or `stl` using explicit trust, `-D` defines, cancellation, and WASM runtime support.
pub fn export_with(name: &str, text: &str, mut read: impl FnMut(&str) -> Option<String>, ext: &str, opts: &RunOpts<'_>) -> Result<Vec<u8>, String> {
    if opts.cancel.is_cancelled() {
        return Err("export cancelled".into());
    }
    let cancel = opts.cancel;
    let (main, files, notes, _) = crate::scad::collect_tracked(name, text, |p| {
        if cancel.is_cancelled() {
            return None;
        }
        read(p)
    });
    if cancel.is_cancelled() {
        return Err("export cancelled".into());
    }
    let ran = execute_backend(&files, &main, ext, opts)?;
    if ran.cancelled {
        return Err("export cancelled".into());
    }
    if ran.timed_out {
        return Err(format!("could not make the {}: stopped after {} s", ext.to_uppercase(), opts.timeout.as_secs()));
    }
    let (lines, _) = console(&ran.log, &notes);
    let why = lines.iter().find(|(l, _)| *l == Level::Error).map_or(String::new(), |(_, s)| format!(": {s}"));
    ran.data.filter(|d| ran.ok && !d.is_empty()).ok_or_else(|| format!("could not make the {}{why}", ext.to_uppercase()))
}

/// A page's part as a file of another kind, `3mf` or `stl`, made by openscad. An error says why there is none.
#[cfg(test)]
pub fn export(name: &str, text: &str, read: impl FnMut(&str) -> Option<String>, ext: &str) -> Result<Vec<u8>, String> {
    let cancel = Cancel::default();
    let opts = RunOpts::own(&[], &cancel);
    export_with(name, text, read, ext, &opts)
}

/// A picture as a PNG file's bytes, from straight RGBA.
pub fn png(w: u32, h: u32, px: &[u8]) -> Option<Vec<u8>> {
    rune::DragImage::rgba(w, h, px).map(|d| d.png_data().to_vec())
}

/// Pure-Rust standard base64 encoder (used on both native and `wasm32` for Save view).
pub fn encode_base64(input: &[u8]) -> String {
    const TABLE: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::with_capacity(input.len().div_ceil(3) * 4);
    for chunk in input.chunks(3) {
        let b0 = u32::from(chunk[0]);
        let b1 = chunk.get(1).copied().map_or(0, u32::from);
        let b2 = chunk.get(2).copied().map_or(0, u32::from);
        let n = (b0 << 16) | (b1 << 8) | b2;
        out.push(TABLE[((n >> 18) & 63) as usize] as char);
        out.push(TABLE[((n >> 12) & 63) as usize] as char);
        out.push(if chunk.len() > 1 { TABLE[((n >> 6) & 63) as usize] as char } else { '=' });
        out.push(if chunk.len() > 2 { TABLE[(n & 63) as usize] as char } else { '=' });
    }
    out
}

/// Companion thumbnail page name for Save view (`<name>-view`), matching `ui-src/scad/shell.js`.
pub fn view_page_name(page_name: &str) -> String {
    format!("{page_name}-view")
}

/// HTML comment marker on the first line of a Save view page so subsequent saves
/// only overwrite a previously saved view and never clobber an owner-authored page.
pub fn view_page_marker(page_name: &str) -> String {
    let leaf: String = page_name.rsplit('/').next().unwrap_or(page_name).chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"')).collect();
    format!("<!-- a view of {leaf}.scad, saved from its 3D pane.")
}

/// Builds the HTML body for a Save view thumbnail page containing the embedded PNG.
pub fn view_page_html(page_name: &str, png_bytes: &[u8]) -> String {
    let leaf: String = page_name.rsplit('/').next().unwrap_or(page_name).chars().filter(|c| !matches!(c, '<' | '>' | '&' | '"')).collect();
    let mark = view_page_marker(page_name);
    let b64 = encode_base64(png_bytes);
    format!("{mark} Saving the view again replaces it. -->\n<img alt=\"{leaf}\" src=\"data:image/png;base64,{b64}\" style=\"max-width:100%\">\n")
}

/// Whether an existing `<name>-view` page was generated by Save view and may be replaced.
pub fn can_replace_view_page(existing_kind: &str, existing_body: &str, page_name: &str) -> bool {
    existing_kind == "html" && existing_body.starts_with(&view_page_marker(page_name))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_part_is_exported_as_3mf_when_openscad_is_here() {
        if locate().is_none() {
            assert!(export("a", "cube(1);", |_| None, "3mf").unwrap_err().contains("openscad.org"));
            return;
        }
        // a 3MF is a zip, which starts PK, and holds the model
        let file = export("a", "cube([3, 4, 5]);", |_| None, "3mf").unwrap();
        assert_eq!(&file[..2], b"PK");
        assert!(file.len() > 200);
        let why = export("b", "cube(;", |_| None, "3mf").unwrap_err();
        assert!(why.starts_with("could not make the 3MF: ERROR"), "{why}");
        // a picture is a PNG of its own size
        let shot = png(2, 1, &[255, 0, 0, 255, 0, 0, 0, 0]).unwrap();
        assert_eq!(&shot[..8], b"\x89PNG\r\n\x1a\n");
        assert_eq!((&shot[16..20], &shot[20..24]), (&2u32.to_be_bytes()[..], &1u32.to_be_bytes()[..]));
        assert!(png(2, 2, &[0; 3]).is_none());
    }

    /// A binary STL of `n` triangles from corner numbers.
    fn stl(tris: &[[f32; 9]]) -> Vec<u8> {
        let mut b = vec![0u8; 80];
        b.extend((tris.len() as u32).to_le_bytes());
        for t in tris {
            b.extend([0u8; 12]);
            b.extend(t.iter().flat_map(|v| v.to_le_bytes()));
            b.extend([0u8; 2]);
        }
        b
    }

    #[test]
    fn an_stl_is_read_with_its_bounds_and_bad_ones_say_why() {
        let m = parse_stl(&stl(&[[0.0, 0.0, 0.0, 10.0, 0.0, 0.0, 0.0, 250.5, 0.0], [0.0, 0.0, -1.25, 1.0, 1.0, 1.0, 2.0, 2.0, 2.0]])).unwrap();
        assert_eq!((m.tris, m.pos.len(), m.min, m.max), (2, 18, [0.0, 0.0, -1.25], [10.0, 250.5, 2.0]));
        assert_eq!(dims(&m), "10 \u{d7} 250.5 \u{d7} 3.25 mm \u{b7} 2 triangles");
        assert_eq!(dims(&parse_stl(&stl(&[])).unwrap()), "empty");
        assert_eq!(parse_stl(&[0; 20]).unwrap_err(), "the STL is too short");
        let mut cut = stl(&[[0.0; 9]]);
        cut.truncate(100);
        assert_eq!(parse_stl(&cut).unwrap_err(), "the STL is cut short");
        let mut many = vec![0u8; 84];
        many[80..84].copy_from_slice(&2_000_000u32.to_le_bytes());
        assert_eq!(parse_stl(&many).unwrap_err(), "the part has 2,000,000 triangles, more than the viewer draws (1,000,000)");
        assert_eq!(parse_stl(&stl(&[[f32::INFINITY, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0, 0.0]])).unwrap_err(), "the part has no size the viewer can draw: a corner is not a finite number");
        assert_eq!((grouped(0), grouped(999), grouped(1000), grouped(1_234_567)), ("0".into(), "999".into(), "1,000".into(), "1,234,567".into()));
        assert_eq!((mm(100.0), mm(99.999), mm(0.5), mm(123.45)), ("100".into(), "100".into(), "0.5".into(), "123.4".into()));
    }

    #[test]
    fn the_console_marks_errors_and_warnings_and_counts_them() {
        let log: Vec<String> = ["Could not initialize localization (application path is '/').", "ECHO: 3", "WARNING: Ignoring unknown variable 'q'", "ERROR: Parser error: syntax error in file a.scad, line 2"].map(String::from).into();
        let (lines, head) = console(&log, &["line 1 of a: /etc/passwd: only lattice pages can be included, by a relative path".into()]);
        assert_eq!(lines.iter().map(|(l, _)| *l).collect::<Vec<_>>(), [Level::Warning, Level::Plain, Level::Warning, Level::Error]);
        assert_eq!(head, "Console (1 error)");
        assert_eq!(console(&log[..3], &[]).1, "Console (1 warning)");
        assert_eq!(console(&log[..3], &["x".into()]).1, "Console (2 warnings)");
        assert_eq!(console(&log[..2], &[]).1, "Console");
    }

    #[test]
    fn a_page_is_drawn_when_openscad_is_here() {
        if locate().is_none() {
            assert!(draw("a", "cube(1);", |_| None).status.contains("openscad.org"));
            return;
        }
        let mut asked = Vec::new();
        let d = draw("parts/a", "include <lib.scad>\ninclude </etc/hostname>\ncube([10, 20, w]);\necho(\"w is\", w);\n", |p| {
            asked.push(p.to_owned());
            (p == "parts/lib").then(|| "w = 5;".to_owned())
        });
        assert_eq!(asked, ["parts/lib"]);
        assert_eq!(d.included, ["parts/lib"]);
        assert!(!d.bad, "{} {:?}", d.status, d.lines);
        let m = d.mesh.unwrap();
        assert_eq!((m.tris, m.min, m.max), (12, [0.0, 0.0, 0.0], [10.0, 20.0, 5.0]));
        assert!(d.status.ends_with("10 \u{d7} 20 \u{d7} 5 mm \u{b7} 12 triangles"), "{}", d.status);
        assert!(d.lines.iter().any(|(l, s)| *l == Level::Plain && s == "ECHO: \"w is\", 5"), "{:?}", d.lines);
        assert!(d.lines.iter().any(|(l, s)| *l == Level::Warning && s.contains("only lattice pages can be included")));
        assert!(d.lines.iter().all(|(_, s)| !s.contains("lattice-scad-")), "the run's own folder is not named: {:?}", d.lines);
        assert_eq!(d.stl.map(|b| b.len()), Some(84 + 12 * 50));
        let broken = draw("b", "cube(;\n", |_| None);
        assert!(broken.bad && broken.mesh.is_none());
        assert_eq!(broken.status, "OpenSCAD reported an error, see the console");
        assert!(broken.head.starts_with("Console (") && broken.lines.iter().any(|(l, _)| *l == Level::Error), "{:?}", broken.lines);
        let nothing = draw("c", "x = 1;\n", |_| None);
        assert!(nothing.bad && nothing.mesh.is_none(), "{}", nothing.status);
        let left = std::fs::read_dir(std::env::temp_dir()).unwrap().flatten().filter(|e| e.file_name().to_string_lossy().starts_with(&format!("lattice-scad-{}-", std::process::id()))).count();
        assert_eq!(left, 0);
    }

    #[cfg(unix)]
    #[test]
    fn run_uses_private_temp_dir_and_caps_output_size() {
        use std::os::unix::fs::PermissionsExt;
        let tmp = crate::api::make_temp_dir("lattice-scad-test").unwrap();
        assert_eq!(std::fs::metadata(&tmp).unwrap().permissions().mode() & 0o777, 0o700);
        let _ = std::fs::remove_dir_all(&tmp);
        let dir = std::env::current_exe().unwrap().parent().unwrap().join(format!("lattice-scad-exe-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("fake-openscad");
        std::fs::write(
            &exe,
            "#!/bin/sh\nperm=$(stat -c '%a' . 2>/dev/null || stat -f '%Lp' .)\n[ \"$perm\" = \"700\" ] || { echo \"ERROR: bad perm $perm\"; exit 1; }\nwhile [ $# -gt 0 ]; do\n  if [ \"$1\" = \"-o\" ]; then out=\"$2\"; shift 2; else shift; fi\ndone\ndd if=/dev/zero of=\"$out\" bs=1 count=1 seek=68000000 2>/dev/null\n",
        )
        .unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let ran = run(&exe, &[("/w/a.scad".into(), "cube(1);".into())], "/w/a.scad", &[], "stl", Duration::from_secs(10));
        assert!(!ran.ok && ran.data.is_none(), "output over 64 MiB must be refused: {:?}", ran.log);
        assert!(ran.log.iter().any(|l| l.contains("over 64 MB")), "{:?}", ran.log);
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[test]
    fn console_line_parses_main_file_and_ignores_other_files() {
        let main = "/w/parts/box.scad";
        assert_eq!(console_line("ERROR: Parser error: syntax error in file /w/parts/box.scad, line 12", main), Some(12));
        assert_eq!(console_line("WARNING: Ignoring unknown variable 'x' in file \"parts/box.scad\", line 4", main), Some(4));
        assert_eq!(console_line("ERROR: syntax error in file box.scad, line 9", main), Some(9));
        assert_eq!(console_line("ERROR: syntax error in file /w/parts/lib.scad, line 3", main), None);
        assert_eq!(console_line("WARNING: line 3 of parts/box: only lattice pages can be included", main), Some(3));
        assert_eq!(console_line("WARNING: line 3 of lib/part: only lattice pages can be included", main), None);
        assert_eq!(console_line("ERROR: Parser error in line 7: unexpected token", main), None);
        assert_eq!(console_line("ECHO: \"online 3 items\"", main), None);
        assert_eq!(console_line("WARNING: something on line 0", main), None);
    }

    #[cfg(unix)]
    #[test]
    fn timeout_kills_process_group_and_does_not_hang_on_grandchild_pipes() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::current_exe().unwrap().parent().unwrap().join(format!("lattice-scad-timeout-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("fake-slow-openscad");
        std::fs::write(&exe, "#!/bin/sh\nsleep 30 &\nwait\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let t0 = Instant::now();
        let ran = run(&exe, &[("/w/a.scad".into(), "cube(1);".into())], "/w/a.scad", &[], "stl", Duration::from_millis(150));
        assert!(ran.timed_out && !ran.ok && ran.data.is_none());
        assert!(t0.elapsed() < Duration::from_secs(3), "timed-out run must not hang on grandchild pipes: {:?}", t0.elapsed());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(unix)]
    #[test]
    fn cancel_handle_kills_superseded_child_process_promptly() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::current_exe().unwrap().parent().unwrap().join(format!("lattice-scad-cancel-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let exe = dir.join("fake-cancel-openscad");
        std::fs::write(&exe, "#!/bin/sh\nsleep 30 &\nwait\n").unwrap();
        std::fs::set_permissions(&exe, std::fs::Permissions::from_mode(0o755)).unwrap();
        let cancel = Cancel::new();
        let cancel_bg = cancel.clone();
        std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(80));
            cancel_bg.cancel();
        });
        let t0 = Instant::now();
        let ran = run_with_cancel(&exe, &[("/w/a.scad".into(), "cube(1);".into())], "/w/a.scad", &[], "stl", Duration::from_secs(30), &cancel);
        assert!(ran.cancelled && !ran.ok && !ran.timed_out && ran.data.is_none());
        assert!(t0.elapsed() < Duration::from_secs(3), "cancel must kill running child immediately: {:?}", t0.elapsed());
        let _ = std::fs::remove_dir_all(&dir);
    }

    #[cfg(not(target_arch = "wasm32"))]
    #[test]
    fn remote_pages_never_run_local_binary_and_use_sandboxed_wasm_runtime() {
        // Without a WASM runtime available, Trust::Remote MUST refuse instead of falling back to local openscad.
        let cancel = Cancel::new();
        let opts = RunOpts {
            trust: Trust::Remote,
            defs: &[],
            cancel: &cancel,
            conn: None,
            status: None,
            wasm_runtime: None,
            wasm_host: None,
            timeout: Duration::from_secs(10),
        };
        let d = draw_with("remote/part", "cube(1);", |_| None, &opts);
        assert!(d.bad && d.mesh.is_none());
        assert!(d.status.contains("local OpenSCAD binary is never run on remote pages"), "{}", d.status);

        // With a mock WASM runtime + real sandboxed JS host (deno or node --permission),
        // verify end-to-end execution, Liberation fonts mounting, -D forwarding, and /etc/passwd isolation.
        let Some(host) = locate_wasm_host() else {
            return;
        };
        let rt_dir = crate::api::make_temp_dir("lattice-scad-mock-rt").unwrap();
        std::fs::create_dir_all(rt_dir.join("fonts")).unwrap();
        std::fs::write(rt_dir.join("package.json"), "{\"type\":\"module\"}\n").unwrap();
        // Minimal valid WebAssembly module header + version (8 bytes: \0asm\x01\x00\x00\x00).
        std::fs::write(rt_dir.join("openscad.wasm"), b"\0asm\x01\x00\x00\x00").unwrap();
        std::fs::write(rt_dir.join("fonts/LiberationSans-Regular.ttf"), b"TTF-MOCK").unwrap();
        // Mock Emscripten openscad.js that checks fonts, -D args, and verifies /etc/passwd cannot be read.
        let mock_js = r#"
import { readFileSync } from "node:fs";
export default async function OpenSCAD(opts) {
  const mem = new Map();
  const M = { ENV: {} };
  for (const fn of opts.preRun || []) fn(M);
  await new Promise((res) => opts.instantiateWasm({}, () => res()));
  return {
    FS: {
      mkdir() {},
      writeFile(p, d) { mem.set(p, d); },
      readFile(p) {
        if (!mem.has(p)) throw new Error("ENOENT " + p);
        return mem.get(p);
      },
    },
    callMain(args) {
      let hostBlocked = false;
      try { readFileSync("/etc/passwd"); } catch { hostBlocked = true; }
      opts.print("ECHO: hostBlocked=" + hostBlocked + " fontconf=" + M.ENV.FONTCONFIG_FILE + " hasFont=" + mem.has("/fonts/LiberationSans-Regular.ttf") + " args=" + args.join(" "));
      // Write a valid 1-triangle binary STL (84 + 50 bytes) to the -o target.
      const outIdx = args.indexOf("-o");
      const outPath = args[outIdx + 1];
      const buf = new Uint8Array(134);
      const dv = new DataView(buf.buffer);
      dv.setUint32(80, 1, true);
      // Triangle (0,0,0), (10,0,0), (0,20,5)
      const coords = [0, 0, 0, 10, 0, 0, 0, 20, 5];
      coords.forEach((v, i) => dv.setFloat32(96 + i * 4, v, true));
      mem.set(outPath, buf);
      return 0;
    },
  };
}
"#;
        std::fs::write(rt_dir.join("openscad.js"), mock_js).unwrap();
        let rt = load_cached_runtime(&rt_dir).expect("mock runtime should load");
        assert_eq!(rt.fonts.len(), 1);
        let defs = vec!["width=42".to_owned()];
        let opts = RunOpts {
            trust: Trust::Remote,
            defs: &defs,
            cancel: &cancel,
            conn: None,
            status: None,
            wasm_runtime: Some(&rt),
            wasm_host: Some(&host),
            timeout: Duration::from_secs(15),
        };
        let d = draw_with("remote/part", "width = 10;\ncube(width);\n", |_| None, &opts);
        assert!(!d.bad, "sandboxed WASM render failed: {} {:?}", d.status, d.lines);
        let mesh = d.mesh.expect("mesh should parse");
        assert_eq!((mesh.tris, mesh.max), (1, [10.0, 20.0, 5.0]));
        assert!(
            d.lines.iter().any(|(_, s)| s.contains("hostBlocked=true") && s.contains("fontconf=/fonts/fonts.conf") && s.contains("hasFont=true") && s.contains("-D width=42")),
            "expected sandbox isolation, fonts, and -D args in log: {:?}",
            d.lines
        );
        let _ = std::fs::remove_dir_all(&rt_dir);
        assert!(WEB_WORKER_JS.contains("FONTCONFIG_FILE") && WEB_WORKER_JS.contains("instantiateWasm"));
    }

    #[test]
    fn save_view_html_encodes_png_and_guards_owner_pages() {
        let shot = png(2, 1, &[255, 0, 0, 255, 0, 255, 0, 255]).unwrap();
        assert_eq!(view_page_name("parts/box"), "parts/box-view");
        let html = view_page_html("parts/box", &shot);
        assert!(html.starts_with("<!-- a view of box.scad, saved from its 3D pane."));
        assert!(html.contains("src=\"data:image/png;base64,iVBORw0KGgo"));
        assert!(can_replace_view_page("html", &html, "parts/box"));
        assert!(!can_replace_view_page("md", &html, "parts/box"));
        assert!(!can_replace_view_page("html", "<h1>My custom page</h1>", "parts/box"));
        assert!(!can_replace_view_page("html", &html, "parts/other"));
        // Base64 standard vectors.
        assert_eq!(encode_base64(b""), "");
        assert_eq!(encode_base64(b"f"), "Zg==");
        assert_eq!(encode_base64(b"fo"), "Zm8=");
        assert_eq!(encode_base64(b"foo"), "Zm9v");
        assert_eq!(encode_base64(b"foobar"), "Zm9vYmFy");
    }
}
