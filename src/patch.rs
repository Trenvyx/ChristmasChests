//! Picks the replacement for a chest texture, loose or inside a .brarchive.
use std::sync::OnceLock;

const MAGIC: &[u8] = &[0x7d, 0x27, 0x25, 0xb1, 0xa0, 0x52, 0x70, 0x26];

pub fn texture(path: &str) -> Option<&'static [u8]> {
    static SINGLE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    static DOUBLE: OnceLock<Option<Vec<u8>>> = OnceLock::new();
    if let Some((_, name)) = path.rsplit_once("textures/blocks/") { return block(name); }
    let (_, name) = path.rsplit_once("textures/entity/chest/")?;
    match name {
        "normal.png" | "trapped.png" => SINGLE.get_or_init(crate::chest::single).as_deref(),
        "double_normal.png" | "trapped_double.png" => DOUBLE.get_or_init(crate::chest::double).as_deref(),
        _ => None,
    }
}

fn u32_at(d: &[u8], at: usize) -> usize {
    u32::from_le_bytes([d[at], d[at + 1], d[at + 2], d[at + 3]]) as usize
}

/// Appends our PNGs to the archive and repoints the chest entries at them.
pub fn archive(path: &str, src: &[u8]) -> Option<Vec<u8>> {
    if src.len() < 16 || &src[..8] != MAGIC { return None; }
    let count = u32_at(src, 8);
    let base = count.checked_mul(256)?.checked_add(16)?;
    if base > src.len() { return None; }
    let dir = path.replace("__brarchive/", "");
    let dir = dir.trim_end_matches(".brarchive");
    let mut out = src.to_vec();
    let mut changed = false;
    for i in 0..count {
        let rec = 16 + 256 * i;
        let n = src[rec] as usize;
        if n > 247 { return None; }
        let Ok(name) = std::str::from_utf8(&src[rec + 1..rec + 1 + n]) else { continue };
        let Some(data) = texture(&format!("{dir}/{name}")) else { continue };
        let off = (out.len() - base) as u32;
        out.extend_from_slice(data);
        out[rec + 248..rec + 252].copy_from_slice(&off.to_le_bytes());
        out[rec + 252..rec + 256].copy_from_slice(&(data.len() as u32).to_le_bytes());
        changed = true;
        crate::log(&format!("patched {dir}/{name}"));
    }
    changed.then_some(out)
}

// Inventory icons: the game draws these from block textures, not the chest model.
fn block(name: &str) -> Option<&'static [u8]> {
    static CELLS: [OnceLock<Option<Vec<u8>>>; 3] = [OnceLock::new(), OnceLock::new(), OnceLock::new()];
    let face = match name {
        "chest_top.png" => 0,
        "chest_side.png" => 1,
        "chest_front.png" | "trapped_chest_front.png" => 2,
        _ => return None,
    };
    CELLS[face].get_or_init(|| crate::chest::icon(face)).as_deref()
}
