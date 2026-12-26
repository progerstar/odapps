# wdtmon-rs

A small widget that keeps a USB WatchDog Pro2 or Lite fed over **USB HID**,
written in Rust with [egui](https://github.com/emilk/egui). It replaces the
Qt `qt/wdtmon3-mini` and follows the Pro2 **1.8U** firmware
(`opendev/usb-watchdog`), while still working with older Pro2 and Lite
devices.

HID needs no driver and no serial port: the monitor talks to the HID
interface of the watchdog's composite CDC + HID device (`0483:A26D`) and can
run next to a program that uses the serial side, the Qt wdtmon3 included.

## What it does

- Sends the heartbeat (HID command 1, `~U`) every 2.5 s and reads the device
  state after each one: CH1/CH2, the IN/TEMP channel (input, output or the
  DS18B20 temperature) and, on 1.8U, the self-check flags (ADC, settings
  flash, odometer).
- Device settings: the timeout, CH1/CH2 modes and pulse lengths, the reboot
  limit, the IN/TEMP channel and the temperature limit with its sensor. They
  are written back through HID feature report 5 (`SET_REPORT`, the `~W`
  characters plus the `~i` byte) and the result is read from byte 15 of the
  data report. Pro2 firmware before 1.8U has no HID writes: the settings are
  shown read only and the Qt wdtmon3 changes them over the serial port.
- Green LED on/off and timer suspend (`~L`, `~P`), pushed again whenever the
  device connects.
- Reset, power cycle and shut-down tests (`~T1`/`~T2`/`~T3`) and the
  self-test (`~T0`) on the Pro2, each asked for first. Switching to another
  watchdog cancels a pending confirmation.
- Several watchdogs: **Auto** serves the first one found; a chosen serial
  number is followed across re-plugging and never swapped for another device.
- Asks before quitting while the timer runs and can suspend it so the PC is
  not restarted after the monitor exits.
- Linux: when the hidraw node is not accessible, offers the udev rule and the
  command that installs it.
- Tray icon coloured by state; closing the window keeps the monitor in the
  tray. Single instance: starting it again shows the window.
- Optional web server (below), optional rotating log file, English and
  Russian, light and dark theme, autostart, start hidden, always on top.

There is no firmware update: the monitor never sends the bootloader commands
(HID 18/19).

## The window

A borderless strip, 540×104: the state disc (it pulses on every heartbeat),
the model and firmware, the heartbeat status with the device timeout, the
channel states, and buttons for the LED and the three PC actions. Drag it by
any empty spot. The gear grows the window into a settings drawer; Esc closes
it. Confirmations replace the strip's text instead of opening dialogs.

Device settings are edited in the drawer and stay local until **Save to the
watchdog**; **Defaults** fills in the factory values the same way. Saving
restarts the device timer. If you had suspended it, the monitor sends the
pause command again after the write finishes. When a write takes longer
than expected, the monitor continues checking on each heartbeat. If the
connection drops during a write, reconnect the same watchdog. The monitor
uses its serial number to resume checking the result. Further writes stay
disabled until the previous write has a known result. Wait for the monitor
to confirm the pause before quitting.

## Build

Rust 1.95 or newer with the dependencies in `Cargo.lock`.

```sh
cargo build --release --locked      # target/release/wdtmon-rs
cargo test --locked
```

Linux needs `libudev-dev` (hidapi's hidraw backend) to build. At run time the
tray needs a StatusNotifierItem host: KDE, XFCE, Cinnamon, … or GNOME with the
AppIndicator extension; without one, closing the window quits.

Windows and macOS build with no extra dependencies.

### Linux device access

If the monitor cannot access the hidraw device, click **How to fix** and
copy the installation command. It uses the full path to a copy of the udev
rule in the application data directory.

To install the rule from the source tree, run this from `rust/wdtmon-rs`.

```sh
sudo cp assets/99-opendev-hid.rules /etc/udev/rules.d/ \
  && sudo udevadm control --reload-rules && sudo udevadm trigger
```

Then re-plug the watchdog.

## Usage

```text
wdtmon-rs [--hidden] [--serial <number|auto>] [--lang <system|en|ru>] [--reset]
```

`--hidden` starts in the tray, `--reset` forgets the settings. Settings live
in the per-user configuration directory
(`~/.config/wdtmon-rs/config.json` on Linux); the log file in the data
directory (`~/.local/share/wdtmon-rs/wdtmon-rs.log`). A config file that
does not parse is renamed to `config.json.bad` and the defaults are used.

## Web server

The server is off by default. Once enabled, open
[`http://127.0.0.1:34242/`](http://127.0.0.1:34242/) on the same PC.

| Request | Answer |
| --- | --- |
| `GET /` | status page with Update / Reset / Hard reset buttons (the reset buttons ask first) |
| `GET /data` | JSON: `time`, `ch1`, `ch2`, `ch3` as in wdtmon3-mini, plus `connected`, `serial`, `model`, `firmware` |
| `POST /` | A form with the current token and one action (`ping=1`, `reset=1` or `hreset=1`). The page includes the selected device's serial number. |

Include the `serial` field in scripts to bind an action to one watchdog.
If another device is selected, the server returns HTTP 409. A request
without `serial` targets the device selected when the server handles it.

The server listens on IPv4 loopback. Its HTTP `Host` check accepts
`localhost`, names ending in `.localhost`, `127.0.0.1` and `[::1]`.
There is no IPv6 listener.

**Remote access allows control of the PC.** Setting `"remote_access": true`
in the `web` section of the config file makes the server listen on all IPv4
interfaces. Restrict access to trusted clients with a firewall before enabling it.
Anyone who can open the page can obtain the form token. It changes on each
run and does not authenticate users. The page asks for confirmation, but
a direct reset or power-cycle request takes effect without a second prompt.

## Without hardware

Debug builds run on an in-process emulator of a 1.8U Pro2 (two of them, to
show the device selector):

```sh
WDTMON_DEMO=1 cargo run
WDTMON_DEMO=denied cargo run   # the Linux permission problem
```

`WDTMON_DRAWER=1` opens the drawer, `WDTMON_CONFIRM=reset|quit`
starts with a question, `WDTMON_SCREENSHOT=file.png` saves the window
after `WDTMON_SCREENSHOT_DELAY` seconds (4 by default) and quits. The
engine tests use the same emulator.

## Layout

| File | Contents |
| --- | --- |
| `src/hid.rs` | HID reports and commands, parsing, the hidapi transport |
| `src/engine.rs` | Device discovery, heartbeat, state; runs on its own thread |
| `src/demo.rs` | The emulated watchdog (tests, debug builds) |
| `src/app.rs` | The widget and its settings drawer |
| `src/style.rs` | Palettes, fonts and controls |
| `src/web.rs` | The web server |
| `src/tray.rs` | Tray: `ksni` on Linux, `tray-icon` on Windows/macOS |
| `src/icons.rs` | Window and tray icons from the wdtmon3-mini artwork |
| `src/config.rs`, `src/journal.rs`, `src/i18n.rs` | Settings, log file, Russian texts |

On Linux the window leaves the event loop when it goes to the tray (Wayland
cannot hide a window) and `main` opens it again on request; on Windows and
macOS it is hidden in place.
