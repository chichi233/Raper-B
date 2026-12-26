//! 生成胶囊视觉回归参考帧（32 位 BMP）。
//! 用法：cargo run -p hlz-pill --example dump_frames -- crates/hlz-pill/tests/fixtures
//! （在 src 目录执行；仅在本实现渲染器有意变更时才重新生成参考图。）

use hlz_pill::{render_bgra, BAR_IDLE, BARS, HEIGHT, WIDTH};
use std::env;
use std::fs::{self, File};
use std::io::{self, Write};
use std::path::{Path, PathBuf};

fn write_bmp(path: &Path, bgra: &[u8]) -> io::Result<()> {
    let (w, h) = (WIDTH as u32, HEIGHT as u32);
    let pixel_bytes = w as usize * h as usize * 4;
    assert_eq!(bgra.len(), pixel_bytes);
    let file_size = 14 + 40 + pixel_bytes as u32;
    let mut out = Vec::with_capacity(file_size as usize);
    // BITMAPFILEHEADER
    out.extend_from_slice(b"BM");
    out.extend_from_slice(&file_size.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&54u32.to_le_bytes());
    // BITMAPINFOHEADER：32bpp BI_RGB，行宽 134*4=536 是 4 的倍数，无行填充。
    out.extend_from_slice(&40u32.to_le_bytes());
    out.extend_from_slice(&w.to_le_bytes());
    out.extend_from_slice(&h.to_le_bytes());
    out.extend_from_slice(&1u16.to_le_bytes());
    out.extend_from_slice(&32u16.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&(pixel_bytes as u32).to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&2835u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    out.extend_from_slice(&0u32.to_le_bytes());
    // 自底向上保存：把渲染器的自顶向下行倒序写入。
    for y in (0..h as usize).rev() {
        let row = y * w as usize * 4;
        out.extend_from_slice(&bgra[row..row + w as usize * 4]);
    }
    File::create(path)?.write_all(&out)
}

fn main() -> io::Result<()> {
    let dir: PathBuf = env::args()
        .nth(1)
        .expect("用法: dump_frames <输出目录>")
        .into();
    fs::create_dir_all(&dir)?;

    let idle = render_bgra(1.0, &[BAR_IDLE; BARS]);
    let dots = render_bgra(1.0, &[0.0; BARS]);
    let wave = render_bgra(1.0, &[4.0, 9.5, 14.25, 8.75, 5.5]);
    write_bmp(&dir.join("idle_bars.bmp"), &idle)?;
    write_bmp(&dir.join("recording_dots.bmp"), &dots)?;
    write_bmp(&dir.join("recording_wave.bmp"), &wave)?;
    println!("wrote 3 reference frames to {}", dir.display());
    Ok(())
}
