//! Converts Java chest textures to Bedrock's chest layout.
struct Img { w: usize, h: usize, px: Vec<[u8; 4]> }

fn decode(data: &[u8]) -> Option<Img> {
    let mut d = png::Decoder::new(data);
    d.set_transformations(png::Transformations::EXPAND | png::Transformations::STRIP_16);
    let mut r = d.read_info().ok()?;
    let mut buf = vec![0; r.output_buffer_size()];
    let info = r.next_frame(&mut buf).ok()?;
    let px = buf[..info.buffer_size()].chunks(info.color_type.samples()).map(|p| match p.len() {
        4 => [p[0], p[1], p[2], p[3]],
        3 => [p[0], p[1], p[2], 255],
        2 => [p[0], p[0], p[0], p[1]],
        _ => [p[0], p[0], p[0], 255],
    }).collect();
    Some(Img { w: info.width as usize, h: info.height as usize, px })
}

fn encode(img: &Img) -> Option<Vec<u8>> {
    let mut out = Vec::new();
    let mut e = png::Encoder::new(&mut out, img.w as u32, img.h as u32);
    e.set_color(png::ColorType::Rgba);
    e.set_depth(png::BitDepth::Eight);
    let mut w = e.write_header().ok()?;
    w.write_image_data(&img.px.concat()).ok()?;
    w.finish().ok()?;
    Some(out)
}

/// `halves` is [single] or [right, left].
fn convert(halves: &[&[u8]]) -> Option<Vec<u8>> {
    let src: Vec<Img> = halves.iter().map(|d| decode(d)).collect::<Option<_>>()?;
    let n = src.len();
    let s = src[0].w / 64; // HD textures scale up
    if s == 0 || src.iter().any(|i| i.w != 64 * s || i.h != 64 * s) { return None; }
    let mut out = Img { w: 64 * s * n, h: 64 * s, px: vec![[0; 4]; 64 * s * n * 64 * s] };

    // (v, height, depth, width of one half): base, lid, knob
    let boxes = [(19, 10, 14, if n == 1 { 14 } else { 15 }),
                 (0, 5, 14, if n == 1 { 14 } else { 15 }),
                 (0, 4, 1, if n == 1 { 2 } else { 1 })];
    for (v, h, d, w) in boxes {
        let total = w * n;
        for (i, img) in src.iter().enumerate() {
            let o = i * w;
            let mut copy = |to: (usize, usize), from: (usize, usize), size: (usize, usize), fx: bool| {
                let (cw, ch) = (size.0 * s, size.1 * s);
                for y in 0..ch {
                    for x in 0..cw {
                        let sx = from.0 * s + if fx { cw - 1 - x } else { x };
                        let sy = from.1 * s + ch - 1 - y;
                        out.px[(to.1 * s + y) * out.w + to.0 * s + x] = img.px[sy * img.w + sx];
                    }
                }
            };
            // top row: up and down swap, flipped vertically
            copy((d + o, v), (d + w, v), (w, d), false);
            copy((d + total + o, v), (d, v), (w, d), false);
            // side row: every face turned 180, front and back swap
            copy((d + o, v + d), (2 * d + w, v + d), (w, h), true);
            copy((2 * d + total + (n - 1 - i) * w, v + d), (d, v + d), (w, h), true);
            if i == 0 { copy((0, v + d), (0, v + d), (d, h), true); }
            if i == n - 1 { copy((d + total, v + d), (d + w, v + d), (d, h), true); }
        }
    }
    encode(&out)
}

pub fn single() -> Option<Vec<u8>> {
    convert(&[include_bytes!("../assets/christmas.png")])
}

pub fn double() -> Option<Vec<u8>> {
    convert(&[include_bytes!("../assets/christmas_right.png"), include_bytes!("../assets/christmas_left.png")])
}

/// 16x16 block face cut from the single chest: 0 top, 1 side, 2 front.
pub fn icon(face: usize) -> Option<Vec<u8>> {
    let img = decode(&single()?)?;
    let s = img.w / 64;
    let at = |x: usize, y: usize| img.px[y * s * img.w + x * s];
    let mut px = Vec::with_capacity(256);
    for y in 0..16usize {
        for x in 0..16usize {
            // 14x14 face stretched to 16x16 by repeating the edges
            let (x, y) = (x.saturating_sub(1).min(13), y.saturating_sub(1).min(13));
            px.push(if face == 0 {
                at(14 + x, y)
            } else if face == 2 && (6..8).contains(&x) && (3..7).contains(&y) {
                at(1 + x - 6, 1 + y - 3) // latch
            } else {
                let u = if face == 1 { x } else { 14 + x };
                // lid covers the top 5 rows, the base sits below it
                at(u, if y < 5 { 14 + y } else { 33 + y - 4 })
            });
        }
    }
    encode(&Img { w: 16, h: 16, px })
}
