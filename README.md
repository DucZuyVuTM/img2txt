# img2txt

Converts images into ASCII art, written in Rust.

## Features

- Reads PNG, JPEG, GIF, BMP and WebP images
- Optional 24-bit color
- Background removal
- Plain text, ANSI or HTML output

## Installation

Requires [Rust](https://rustup.rs) 1.88 or newer.

```bash
git clone https://github.com/DucZuyVuTM/img2txt.git
cd img2txt
cargo build --release
```

## Usage

```bash
cargo run --release -- <INPUT> [OPTIONS]
```

Examples:

```bash
# Print to the terminal (100 characters wide)
cargo run --release -- photo.png

# Color, no background, 200 characters wide
cargo run --release -- photo.png -c -r -w 200

# Detailed HTML page, open it in a browser
cargo run --release -- photo.png -c -r -o art.html

# Save as a text file
cargo run --release -- photo.png -o art.txt
```

## Options

| Option | Description |
| --- | --- |
| `-o, --output <FILE>` | Write to a file instead of the terminal. A `.html` extension produces an HTML page. |
| `-w, --width <N>` | Characters per line (1–2000). Default: 100, or up to 800 for HTML. Never exceeds the image width. |
| `-f, --full` | One character per horizontal pixel, up to 2000. Cannot be combined with `--width`. |
| `-c, --color` | Enable color. |
| `-l, --light` | Use on light-background terminals (the default assumes a dark background). |
| `-d, --dark` | HTML with a black background, best for photos. Cannot be combined with `--light`. |
| `-r, --remove-bg` | Remove the solid background, starting from the image edges. |
| `-t, --tolerance <N>` | How much a pixel may differ from the background color and still be removed (0–255, default 20). |
| `-h, --help` | Show help. |
| `-V, --version` | Show the version. |

## Tips

- For detailed results in a terminal, zoom out (`Ctrl` and `-`) and increase `--width`.
- Text files saved with `--color` contain ANSI codes. View them with `cat art.txt`.
- HTML is white by default (best for drawings). For photos use `-d -c` and leave out `-r`.

## Tests

```bash
cargo test
```
