use std::fmt::Write as _;
use std::path::PathBuf;
use std::process::ExitCode;

use clap::Parser;
use image::{imageops::FilterType, RgbaImage};

/// A character chart ranging from "light" to "bold."
/// The white space is reserved for the background, which has been removed.
const DENSITY: &[u8] = b".:-=+*#%@";

/// Convert an image to ASCII art.
#[derive(Parser)]
#[command(version, about)]
struct Args {
    /// Input image (png, jpg, gif, bmp, webp)
    input: PathBuf,

    /// Write result to file instead of printing to terminal
    #[arg(short, long)]
    output: Option<PathBuf>,

    /// Number of characters per line [default: 100; .html files: equal to image width, max 800]
    #[arg(short, long, value_parser = clap::value_parser!(u32).range(1..=2000))]
    width: Option<u32>,

    /// Maximum detail: each pixel horizontally is a character (max 2000)
    #[arg(short, long, conflicts_with = "width")]
    full: bool,

    /// 24-bit ANSI coloring
    #[arg(short, long)]
    color: bool,

    /// Use for light background terminals (default is dark background)
    #[arg(short, long)]
    light: bool,

    /// HTML file with a black background, suitable for photographs.
    /// The default is a white background, which is suitable for drawings/paintings
    #[arg(short, long, conflicts_with = "light")]
    dark: bool,

    /// Remove uniform background (scan from image border inward)
    #[arg(short, long)]
    remove_bg: bool,

    /// Maximum color deviation still considered background
    #[arg(short, long, default_value_t = 20)]
    tolerance: u8,
}

/// Grid size for characters.
/// Characters are roughly twice as tall as they are wide,
/// so height is divided by the cell aspect ratio.
fn grid_size(img_w: u32, img_h: u32, max_w: u32, aspect: f64) -> (u32, u32) {
    let w = max_w.min(img_w).max(1);
    let h = (img_h as f64 * w as f64 / img_w as f64 / aspect).round() as u32;
    (w, h.max(1))
}

/// Pick a character by perceived brightness (Rec. 709),
/// inverting it when light is true so darker pixels get bolder characters.
fn pick_char(r: u8, g: u8, b: u8, light: bool) -> char {
    // Luminance according to human perception (Rec. 709)
    let mut luma = 0.2126 * r as f32 + 0.7152 * g as f32 + 0.0722 * b as f32;
    if light {
        luma = 255.0 - luma;
    }
    let idx = (luma / 255.0 * (DENSITY.len() - 1) as f32).round() as usize;
    DENSITY[idx.min(DENSITY.len() - 1)] as char
}

/// Remove background: spread from image border to similar color pixels.
/// Pixels of the same color but surrounded by outlines are retained.
fn remove_background(img: &mut RgbaImage, tolerance: u8) {
    let (w, h) = img.dimensions();
    let bg = img.get_pixel(0, 0).0;
    let mut seen = vec![false; w as usize * h as usize];
    let mut stack: Vec<(u32, u32)> = (0..w)
        .flat_map(|x| [(x, 0), (x, h - 1)])
        .chain((0..h).flat_map(|y| [(0, y), (w - 1, y)]))
        .collect();

    while let Some((x, y)) = stack.pop() {
        let i = y as usize * w as usize + x as usize;
        if std::mem::replace(&mut seen[i], true) {
            continue;
        }
        let px = img.get_pixel_mut(x, y);
        if (0..3).any(|c| px.0[c].abs_diff(bg[c]) > tolerance) {
            continue;
        }
        px.0[3] = 0;
        if x > 0 { stack.push((x - 1, y)); }
        if y > 0 { stack.push((x, y - 1)); }
        if x + 1 < w { stack.push((x + 1, y)); }
        if y + 1 < h { stack.push((x, y + 1)); }
    }
}

/// Blend transparent pixels with the background color.
fn blend(channel: u8, alpha: u8, bg: u8) -> u8 {
    let a = alpha as u32;
    ((channel as u32 * a + bg as u32 * (255 - a) + 127) / 255) as u8
}

/// Render the image to a string of characters, optionally with ANSI color codes.
fn render(img: &RgbaImage, color: bool, light: bool) -> String {
    let bg = if light { 255 } else { 0 };
    let mut out = String::new();

    for row in img.rows() {
        let mut last = None;
        for px in row {
            let [r, g, b, a] = px.0;
            // Most of this cell is background/transparent
            if a < 128 {
                out.push(' ');
                continue;
            }
            let (r, g, b) = (blend(r, a, bg), blend(g, a, bg), blend(b, a, bg));
            // Only write color codes when the color changes to keep the file smaller
            if color && last != Some((r, g, b)) {
                let _ = write!(out, "\x1b[38;2;{r};{g};{b}m");
                last = Some((r, g, b));
            }
            out.push(pick_char(r, g, b, light));
        }
        if color {
            out.push_str("\x1b[0m");
        }
        out.push('\n');
    }
    out
}

/// Wrap the results in an HTML page and very small text.
fn to_html(ansi: &str, dark: bool) -> String {
    let body = ansi.replace('&', "&amp;").replace('<', "&lt;");
    let (paper, ink) = if dark { ("#000", "#ddd") } else { ("#fff", "#000") };
    let mut out = format!(
        "<!doctype html><meta charset=\"utf-8\"><body style=\"margin:0;background:{paper};color:{ink}\">\
         <pre style=\"font:bold 4px/4px 'Courier New',monospace\">"
    );
    // Convert ANSI color codes into colored <b> tags
    let mut open = false;
    for (i, part) in body.split('\x1b').enumerate() {
        if i == 0 {
            out.push_str(part);
            continue;
        }
        let (code, text) = part.split_once('m').unwrap_or(("", part));
        if open {
            out.push_str("</b>");
        }
        open = false;
        if let Some(rgb) = code.strip_prefix("[38;2;") {
            let rgb = rgb.replace(';', ",");
            let _ = write!(out, "<b style=\"color:rgb({rgb})\">");
            open = true;
        }
        // For colored text on a black background:
        // since the color already conveys brightness,
        // use only bold characters for a smooth appearance.
        if dark && open {
            for (j, c) in text.chars().enumerate() {
                out.push(match c {
                    ' ' | '\n' => c,
                    _ => ['@', '#', 'W', '8', 'B'][(i + j) % 5],
                });
            }
        } else {
            out.push_str(text);
        }
    }
    out.push_str("</pre>\n");
    out
}

/// Main logic: read image, optionally remove background,
/// resize, render to text or HTML, write output.
fn run(args: Args) -> Result<(), Box<dyn std::error::Error>> {
    let mut img = image::open(&args.input)
        .map_err(|e| format!("could not read {}: {e}", args.input.display()))?
        .to_rgba8();

    if args.remove_bg {
        remove_background(&mut img, args.tolerance);
    }

    let html = args
        .output
        .as_ref()
        .and_then(|p| p.extension())
        .is_some_and(|e| e.eq_ignore_ascii_case("html"));
    let max_w = match args.width {
        Some(w) => w,
        None if args.full => 2000,
        None if html => 800,
        None => 100,
    };
    // A character cell in HTML is 0.6em wide and 1em high
    let aspect = if html { 5.0 / 3.0 } else { 2.0 };
    let (w, h) = grid_size(img.width(), img.height(), max_w, aspect);
    // Lanczos3 preserves fine details (such as thin lines or whiskers) better when downscaling
    let mut small = image::imageops::resize(&img, w, h, FilterType::Lanczos3);
    // On a white background, very faint, thin gray lines: darken using gamma (white remains white)
    // On a black background, the opposite: brighten colors to fill gaps between characters
    let gamma = if args.dark { 0.55 } else { 2.2 };
    if html {
        for px in small.pixels_mut() {
            for c in &mut px.0[..3] {
                *c = (255.0 * (*c as f32 / 255.0).powf(gamma)).round() as u8;
            }
        }
    }
    let mut text = render(&small, args.color, args.light || (html && !args.dark));
    if html {
        text = to_html(&text, args.dark);
    }

    match args.output {
        Some(path) => std::fs::write(&path, text)
            .map_err(|e| format!("could not write {}: {e}", path.display()))?,
        None => {
            use std::io::Write;
            match std::io::stdout().write_all(text.as_bytes()) {
                // Ignore broken pipes, for example: `img2txt a.png | head`
                Err(e) if e.kind() != std::io::ErrorKind::BrokenPipe => return Err(e.into()),
                _ => {}
            }
        }
    }
    Ok(())
}

fn main() -> ExitCode {
    match run(Args::parse()) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("Error: {e}");
            ExitCode::FAILURE
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn brightness_follows_terminal_theme() {
        assert_eq!(pick_char(255, 255, 255, false), '@');
        assert_eq!(pick_char(0, 0, 0, false), '.');
        assert_eq!(pick_char(0, 0, 0, true), '@');
    }

    #[test]
    fn removes_outer_background_only() {
        let gray = image::Rgba([220, 220, 220, 255]);
        let black = image::Rgba([0, 0, 0, 255]);
        // A black frame surrounding a gray dot in the center
        let mut img = RgbaImage::from_pixel(5, 5, gray);
        for y in 1..4 {
            for x in 1..4 {
                img.put_pixel(x, y, black);
            }
        }
        img.put_pixel(2, 2, gray);
        remove_background(&mut img, 20);
        assert_eq!(img.get_pixel(0, 0).0[3], 0);
        assert_eq!(img.get_pixel(2, 2).0[3], 255);
    }

    #[test]
    fn grid_keeps_aspect_and_never_upscales() {
        assert_eq!(grid_size(200, 100, 100, 2.0), (100, 25));
        assert_eq!(grid_size(10, 10, 100, 2.0), (10, 5));
        assert_eq!(grid_size(1000, 1, 100, 2.0), (100, 1));
    }

    #[test]
    fn color_codes_only_when_enabled() {
        let img = RgbaImage::from_pixel(2, 1, image::Rgba([255, 0, 0, 255]));
        assert!(!render(&img, false, false).contains('\x1b'));
        assert_eq!(render(&img, true, false).matches("38;2;255;0;0").count(), 1);
    }
}
