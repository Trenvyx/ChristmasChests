//! AAsset PLT hooks. Each one passes on to whatever was hooked before it,
//! so it works alongside other asset mods.
use libc::{c_char, c_int, c_void, off_t, size_t};
use plt_rs::DynamicLibrary;
use std::{ffi::CStr, io::{Cursor, Read, Seek, SeekFrom}, mem::transmute, sync::{Mutex, MutexGuard}};
use std::sync::atomic::{AtomicUsize, Ordering::SeqCst};

type Asset = *mut c_void;
type Open = unsafe extern "C" fn(*mut c_void, *const c_char, c_int) -> Asset;
type ReadFn = unsafe extern "C" fn(Asset, *mut c_void, size_t) -> c_int;
type CloseFn = unsafe extern "C" fn(Asset);
type SeekFn = unsafe extern "C" fn(Asset, off_t, c_int) -> off_t;
type LenFn = unsafe extern "C" fn(Asset) -> off_t;
type BufFn = unsafe extern "C" fn(Asset) -> *const c_void;
type FdFn = unsafe extern "C" fn(Asset, *mut off_t, *mut off_t) -> c_int;
type AllocFn = unsafe extern "C" fn(Asset) -> c_int;

const ZERO: AtomicUsize = AtomicUsize::new(0);
static PREV: [AtomicUsize; 13] = [ZERO; 13];
static OURS: Mutex<Vec<(usize, Cursor<&'static [u8]>)>> = Mutex::new(Vec::new());
static CACHE: Mutex<Vec<(String, &'static [u8])>> = Mutex::new(Vec::new());

fn lock() -> MutexGuard<'static, Vec<(usize, Cursor<&'static [u8]>)>> {
    OURS.lock().unwrap_or_else(|e| e.into_inner())
}

fn serve(a: Asset, data: &'static [u8]) {
    let mut w = lock();
    w.retain(|(p, _)| *p != a as usize);
    w.push((a as usize, Cursor::new(data)));
}

// (length, remaining) if this asset is one of ours
fn info(a: Asset) -> Option<(off_t, off_t)> {
    lock().iter().find(|(p, _)| *p == a as usize)
        .map(|(_, c)| (c.get_ref().len() as off_t, c.get_ref().len() as off_t - c.position() as off_t))
}


unsafe extern "C" fn open(man: *mut c_void, name: *const c_char, mode: c_int) -> Asset {
    let prev: Open = transmute(PREV[0].load(SeqCst));
    let a = prev(man, name, mode);
    if a.is_null() || name.is_null() { return a; }
    lock().retain(|(p, _)| *p != a as usize);
    let Ok(path) = CStr::from_ptr(name).to_str() else { return a };
    if !path.contains("resource_packs/vanilla") || !crate::is_christmas() { return a; }
    if let Some(data) = crate::patch::texture(path) {
        crate::log(&format!("replaced {path}"));
        serve(a, data);
    } else if path.ends_with(".brarchive") && path.contains("textures") {
        let mut cache = CACHE.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(&(_, data)) = cache.iter().find(|(p, _)| p == path) {
            serve(a, data);
        } else {
            crate::log(&format!("checking {path}"));
            if let Some(new) = load(path, a) {
                let data: &'static [u8] = new.leak();
                cache.push((path.to_owned(), data));
                serve(a, data);
            }
        }
    }
    a
}

unsafe extern "C" fn read(a: Asset, buf: *mut c_void, count: size_t) -> c_int {
    if let Some((_, c)) = lock().iter_mut().find(|(p, _)| *p == a as usize) {
        let out = std::slice::from_raw_parts_mut(buf as *mut u8, count);
        return c.read(out).map_or(-1, |n| n as c_int);
    }
    let prev: ReadFn = transmute(PREV[1].load(SeqCst));
    prev(a, buf, count)
}

unsafe extern "C" fn close(a: Asset) {
    lock().retain(|(p, _)| *p != a as usize);
    let prev: CloseFn = transmute(PREV[2].load(SeqCst));
    prev(a)
}

unsafe extern "C" fn seek<const I: usize>(a: Asset, off: off_t, whence: c_int) -> off_t {
    if let Some((_, c)) = lock().iter_mut().find(|(p, _)| *p == a as usize) {
        let pos = match whence {
            libc::SEEK_SET if off >= 0 => SeekFrom::Start(off as u64),
            libc::SEEK_CUR => SeekFrom::Current(off as i64),
            libc::SEEK_END => SeekFrom::End(off as i64),
            _ => return -1,
        };
        return c.seek(pos).map_or(-1, |n| n as off_t);
    }
    let prev: SeekFn = transmute(PREV[I].load(SeqCst));
    prev(a, off, whence)
}

unsafe extern "C" fn len<const I: usize>(a: Asset) -> off_t {
    if let Some(i) = info(a) { return i.0; }
    let prev: LenFn = transmute(PREV[I].load(SeqCst));
    prev(a)
}

unsafe extern "C" fn rem<const I: usize>(a: Asset) -> off_t {
    if let Some(i) = info(a) { return i.1; }
    let prev: LenFn = transmute(PREV[I].load(SeqCst));
    prev(a)
}

unsafe extern "C" fn buffer(a: Asset) -> *const c_void {
    let data = lock().iter().find(|(p, _)| *p == a as usize).map(|(_, c)| *c.get_ref());
    if let Some(d) = data { return d.as_ptr().cast(); }
    let prev: BufFn = transmute(PREV[9].load(SeqCst));
    prev(a)
}

// a file descriptor would give the game the original bytes, so refuse for ours
unsafe extern "C" fn fd<const I: usize>(a: Asset, s: *mut off_t, l: *mut off_t) -> c_int {
    if info(a).is_some() { return -1; }
    let prev: FdFn = transmute(PREV[I].load(SeqCst));
    prev(a, s, l)
}

unsafe extern "C" fn allocated(a: Asset) -> c_int {
    if info(a).is_some() { return 0; }
    let prev: AllocFn = transmute(PREV[12].load(SeqCst));
    prev(a)
}

/// Installs (or re-installs) the hooks. False until the game library is loaded.
pub fn ensure() -> bool {
    let list: [(&str, usize); 13] = [
        ("AAssetManager_open", open as usize),
        ("AAsset_read", read as usize),
        ("AAsset_close", close as usize),
        ("AAsset_seek", seek::<3> as usize),
        ("AAsset_seek64", seek::<4> as usize),
        ("AAsset_getLength", len::<5> as usize),
        ("AAsset_getLength64", len::<6> as usize),
        ("AAsset_getRemainingLength", rem::<7> as usize),
        ("AAsset_getRemainingLength64", rem::<8> as usize),
        ("AAsset_getBuffer", buffer as usize),
        ("AAsset_openFileDescriptor", fd::<10> as usize),
        ("AAsset_openFileDescriptor64", fd::<11> as usize),
        ("AAsset_isAllocated", allocated as usize),
    ];
    let Some(entry) = plt_rs::collect_modules().into_iter()
        .find(|l| l.name().contains("libminecraftpe")) else { return false };
    let Ok(lib) = DynamicLibrary::initialize(entry) else { return false };
    let base = lib.library().addr();
    let strings = lib.string_table();
    let Some(symbols) = lib.symbols() else { return false };
    let mut slots = Vec::new();
    macro_rules! collect {
        ($table:expr) => {
            if let Some(t) = $table {
                for e in t.entries().iter() {
                    if let Some(name) = symbols.resolve_name(e.symbol_index() as usize, &strings) {
                        slots.push((name.to_string(), base + e.r_offset as usize));
                    }
                }
            }
        };
    }
    collect!(lib.addend_relocs());
    collect!(lib.plt_rela());
    // open goes last, so the others are ready when it starts serving
    for (i, (name, ours)) in list.iter().enumerate().rev() {
        let Some(&(_, at)) = slots.iter().find(|s| s.0 == *name) else { continue };
        let slot = at as *mut usize;
        unsafe {
            let current = slot.read_volatile();
            if current == *ours { continue; }
            let Ok(_g) = region::protect_with_handle(slot as *const u8, 8, region::Protection::READ_WRITE) else { continue };
            PREV[i].store(current, SeqCst);
            slot.write_volatile(*ours);
        }
    }
    true
}

// Reads the whole archive and returns it, patched if it holds chest textures.
// No seek: the caller serves these bytes instead of the used-up asset.
unsafe fn load(path: &str, a: Asset) -> Option<Vec<u8>> {
    let mut f = PREV[1].load(SeqCst);
    if f == 0 {
        // the game doesn't import AAsset_read, so look it up ourselves
        let lib = libc::dlopen(b"libandroid.so\0".as_ptr().cast(), libc::RTLD_NOW);
        if lib.is_null() { return None; }
        f = libc::dlsym(lib, b"AAsset_read\0".as_ptr().cast()) as usize;
        if f == 0 { return None; }
    }
    let read: ReadFn = transmute(f);
    let mut all = Vec::new();
    let mut buf = [0u8; 16384];
    loop {
        let n = read(a, buf.as_mut_ptr().cast(), buf.len());
        if n <= 0 { break; }
        all.extend_from_slice(&buf[..n as usize]);
    }
    crate::log(&format!("read {} bytes", all.len()));
    if all.is_empty() { return None; }
    let patched = crate::patch::archive(path, &all);
    if patched.is_none() { crate::log("no chest textures in this archive"); }
    Some(patched.unwrap_or(all))
}
