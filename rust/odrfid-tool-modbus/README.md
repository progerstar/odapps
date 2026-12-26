# odrfid-tool-modbus

Configuration utility for the **ODRFID-485** RFID reader with firmware
**4.x** (`opendev/odrfid-rs485`), over Modbus RTU on an RS-485 adapter.
Written in Rust with [egui](https://github.com/emilk/egui) on the code base of
`rust/wdtmon-rs`; it replaces the Qt `qt/odrfidcfgM`, which spoke the AT
tunnel of firmware 3.x.

Firmware 4.0 dropped the AT tunnel for a register model (`MODBUS_MAP.md` of
the firmware): state, settings and card events are plain registers, card
operations go through the command block with a sequence number. This tool
requires firmware 4.x. When it detects a 3.x reader, it directs you to
`ODRFIDConfigM` to configure it. The OSDP firmware gets a tool of its own,
`odrfid-tool-osdp`.

## What it does

- **Connection**: serial port (the list is read again each time it is
  opened), speed, parity, stop bits and the reader's address (1, as on a new
  reader and after a factory reset; firmware 3.x used 95), or a scan of
  addresses 1–247 (several readers found: pick one). The address found
  replaces the scan, so the next connection goes straight there. The
  reader's end-of-frame pause is remembered with the connection: the reader
  answers that much later, and every wait, the scan's too, grows by it.
  A port held by another program is reported as such.
  The reader is identified by input registers 256–260 and function 0x2B;
  the window shows the model, firmware with its build date, serial number,
  operating time, start count and the RFID chip state.
- **Scanning**: autoscan, its period, receiver gain (18…48 dB), the
  automatic LED and beeper, autoread of up to 16 blocks per card.
- **Keys**: Mifare Classic key A/B, Ultralight EV1/NTAG password, Mifare Plus
  AES key.
- **RS-485 bus**: address, speed, parity, stop bits, end-of-frame pause
  (0–100 ms here; a longer one set elsewhere is shown as it is).
  A new line is first tried on the adapter: a speed its driver refuses is
  not sent to the reader. Then the change is written to RAM, applied
  (`0x4150`), checked on the new settings (the same serial number must
  answer there) and only then saved (`0x5341`). If the reader does not
  answer, nothing is saved and a power cycle brings it back on the old
  settings.
- The three settings pages share one draft: a dot in the page list marks
  unsaved changes, the bar at the bottom saves them all to EEPROM or undoes
  local edits. If the reader applies a change in RAM but fails to save it
  to EEPROM, the dot remains and you can retry **Save to the reader**
  without editing again.
- **Card and events**: the selected card (type, UID, SAK, memory), manual
  LED1/LED2/OUT/beeper and beep patterns, the IN input, the event queue with
  autoread data and its acknowledgement.
- **Command block**: every operation of the firmware (0x01…0x38) with its
  parameters and data; a lost answer is resent with the same sequence number,
  an enumeration is followed through status 2. Card operations need autoscan
  off; the page offers to switch it off in RAM until the reader restarts.
  Meanwhile the Scanning page shows the saved value, and saving settings
  stores that one while RAM keeps autoscan off. During the same app session
  the tool remembers this override across reconnects to the same reader
  until its start count changes.
- **Frame log** records each attempted transmission (TX) and the bytes
  received (RX). A TX entry is made before the port write, so it can also
  appear when the write fails. Polling is hidden by default.
  When copying or saving TSV, choose the masked log for support. **Full
  frames can contain card keys, passwords and card data**, even when polling
  is hidden. Check exported files before sharing them.
- **Maintenance**: restart, factory settings (`0x4242`: 115200 8N1,
  address 1 — the tool follows), the RS-485 bootloader for a firmware
  update (holding 128; the port is released for `odhiddfu` or
  `rs485_firmware_update.py`). Each request is sent once. When its answer
  is lost, success is claimed only once the reader is seen to have done it:
  a new start count, an answer at the factory settings, or the
  bootloader's answer to INFO (function 0x41, which the firmware refuses).
- A header strip as in wdtmon-rs: the state disc (it pulses on a new
  card event), the current card, IN/OUT/LED tags, beep, re-read and
  connect/disconnect buttons. Confirmations replace the strip's text.
- English and Russian, light and dark theme.

The reader is polled every 400 ms (input registers 1–24); the event block is
read when the event number changes. A restart is noticed by the start
counter, a silent reader is reported after three failed polls and picked up
again when it answers.

## Build

Rust 1.95 or newer with the dependencies in `Cargo.lock`.

```sh
cargo build --release --locked      # target/release/odrfid-tool-modbus
cargo test --locked
```

Linux needs `libudev-dev` (serialport's USB information) to build. Windows
and macOS build with no extra dependencies.

Packages (AppImage, ZIP, DMG) and GitHub Releases come from the
`odrfid-tool-modbus` workflow: see [`../scripts/README.md`](../scripts/README.md).
A release is a tag `odrfid-tool-modbus-v<version>` matching `Cargo.toml`.

On Linux the serial ports belong to the `dialout` group (`uucp` on Arch);
without it the tool shows the command that adds the user.

## Usage

```text
odrfid-tool-modbus [--port <name>] [-b <baud>] [-p none|odd|even] [-s 1|1.5|2]
                  [-a <1..247|scan>] [-d] [-l system|en|ru] [--reset]
```

The options follow the Qt version (`-b`, `-p`, `-s`, `-a`; address 0 means
scan). A port on the command line, or a remembered one with "Connect when
the tool starts", is connected at once. `-d`/`--dfu` restarts the reader
into its bootloader and quits. `--reset` forgets the settings, which live in
the per-user configuration directory (`~/.config/odrfid-tool-modbus/config.json`
on Linux).

PC serial ports have no 1.5 stop bits; for a reader set to 1.5 the tool
sends 2, which the reader accepts.

## Without hardware

Set `ODRFID_DEMO` in a debug build to use two emulated readers on one
virtual port, with a Classic 1K and an NTAG215 coming and going. The demo
connects at 115200 8N1, address 1, without reading or changing the saved
configuration. Demo scripts only run on the emulator.

```sh
ODRFID_DEMO=1 cargo run
ODRFID_DEMO=1 ODRFID_DEMO_SCRIPT=commands cargo run
```

`ODRFID_DEMO=still` keeps a Classic 1K in the field, `ODRFID_DEMO_PORT`
names the port. `ODRFID_PAGE=connection|scanning|keys|bus|cards|commands|log|service|app`
opens a page, `ODRFID_CONFIRM=reset` starts with a question,
`ODRFID_DEMO_SCRIPT=commands` runs a few card operations and
`ODRFID_DEMO_SCRIPT=edit` leaves unsaved changes (for documentation screenshots),
`ODRFID_SCREENSHOT=file.png` saves the window after
`ODRFID_SCREENSHOT_DELAY` seconds (4 by default) and quits. The engine tests
use the same emulator.

The firmware's own emulator (`opendev/odrfid-rs485/tests/host/emulator.py`,
the production Modbus code on a pseudo-terminal) runs the end-to-end test:

```sh
python3 tests/host/emulator.py          # in odrfid-rs485: prints /dev/pts/N
ODRFID_EMULATOR_PORT=/dev/pts/N cargo test --locked -- --ignored real_reader --nocapture
```

The firmware emulator reports a power-on reset after every restart.
For a physical test reader at the factory address, use `ODRFID_PORT`
instead. The test changes and saves settings, moves the Modbus address,
restores the original settings and requests a software restart.

The window connects to it the same way: `--port /dev/pts/N`.

## Layout

| File | Contents |
| --- | --- |
| `src/modbus.rs` | Line settings, RTU framing and CRC, requests, answer checks |
| `src/serial.rs` | Port list and the `serialport` transport |
| `src/reader.rs` | The 4.x register model: identity, state, settings, events, command block, card types |
| `src/engine.rs` | Connecting and scanning, polling, settings writes, commands; runs on its own thread |
| `src/demo.rs` | The emulated reader (tests, debug builds) |
| `src/app.rs` | The window: strip, page list, pages |
| `src/style.rs` | Palettes, fonts and controls (from wdtmon-rs) |
| `src/traffic.rs` | The frame log |
| `src/config.rs`, `src/i18n.rs`, `src/icons.rs`, `src/sysint.rs` | Settings, Russian texts, window icon, desktop helpers |
