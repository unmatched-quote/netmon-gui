# Network Monitor

A real-time network bandwidth monitor with a graphical interface, written in Rust.

![Screenshot placeholder]

## Features

- **Live bandwidth graph** showing download and upload rates over time
- **Multiple interface support** with dropdown selector
- **Current rates** displayed in human-readable format (B/s, KB/s, MB/s, GB/s)
- **Total transferred data** tracking since application start
- **Peak bandwidth** tracking
- **Dark theme** for comfortable viewing
- Lightweight and efficient

## Prerequisites

You need Rust installed on your system. If you don't have it:

```bash
curl --proto '=https' --tlsv1.2 -sSf https://sh.rustup.rs | sh
```

Then restart your terminal or run:
```bash
source ~/.cargo/env
```

## Building

```bash
cd netmon
cargo build --release
```

The binary will be at `target/release/netmon`.

## Running

```bash
cargo run --release
```

Or after building:
```bash
./target/release/netmon
```

## Usage

1. Launch the application
2. Select your network interface from the dropdown (it auto-selects common interfaces like `eth0`, `wlan0`, etc.)
3. Watch the live graph showing download (green) and upload (blue) bandwidth
4. The graph shows the last 2 minutes of data

## Technical Details

- Reads network statistics from `/proc/net/dev` (Linux-specific)
- Updates every 1 second
- Uses `egui` for the GUI and `egui_plot` for graphing
- Minimal CPU usage

## Troubleshooting

### "No network interfaces found"
Make sure `/proc/net/dev` is readable and you have network interfaces configured.

### Build errors about missing libraries
On some systems, you may need additional development libraries:

```bash
# Ubuntu/Debian/Pop!_OS
sudo apt install libxcb-render0-dev libxcb-shape0-dev libxcb-xfixes0-dev libxkbcommon-dev libssl-dev

# Fedora
sudo dnf install libxcb-devel libxkbcommon-devel openssl-devel
```

## License

MIT
