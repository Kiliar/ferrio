# ferrio

GPIO for Node.js on Linux, written in Rust. A native addon built on the
[`gpiocdev`](https://crates.io/crates/gpiocdev) crate, which talks to the kernel's GPIO character
device (`/dev/gpiochipN`) instead of the deprecated sysfs interface or `/dev/mem`.

- Synchronous `read()` / `write()`
- Edge detection as a promise, with a timeout and cancellation on `close()`
- Active-low (inverted) lines
- Prebuilt for Linux `arm` (armv7 hard-float) and `arm64`

> This is my first Rust project, written to learn the language. The goal is a modern replacement
> for [`rpio`](https://www.npmjs.com/package/rpio). Expect rough edges and breaking changes;
> feedback and code review are welcome.

## Requirements

- Linux with GPIO character device support (uAPI v2, kernel 5.10 or newer)
- A user with read/write access to `/dev/gpiochipN` (on Raspberry Pi OS, membership in the `gpio` group)
- Node.js with Node-API 8

Loading the module on any other platform or architecture throws an error.

## Usage

The package ships both ES module and CommonJS entry points, with TypeScript typings for each:

```js
import {GPIO} from 'ferrio'
// or: const { GPIO } = require('ferrio')

const led = new GPIO.Pin({pinNumber: 17, mode: 'Output'})
led.write(true)
led.close()

const button = new GPIO.Pin({pinNumber: 27, mode: 'Input', readEdge: 'Both'})
console.log(button.read())

const value = await button.readEdge(5000)
if (value === null) {
    console.log('no edge within 5 s')
} else {
    console.log(value ? 'pressed' : 'released')
}
button.close()
```

## API

### `new GPIO.Pin(options)`

Requests the line from the kernel and holds it until `close()` is called. Throws if the chip cannot
be opened or the line is already in use.

| Option         | Type                                         | Description                                                                                        |
|----------------|----------------------------------------------|----------------------------------------------------------------------------------------------------|
| `pinNumber`    | `number`                                     | Line offset on the chip. On a Raspberry Pi this is the BCM GPIO number, not the header pin number. |
| `mode`         | `'Input' \| 'Output'`                        | Direction of the line.                                                                             |
| `chip`         | `string` (optional)                          | Path to the chip, for example `/dev/gpiochip4`. See [Default chip](#default-chip).                 |
| `readEdge`     | `'Rising' \| 'Falling' \| 'Both'` (optional) | Edges to detect. Input pins only; required for `readEdge()`.                                       |
| `initialValue` | `boolean` (optional)                         | Value driven as soon as the line is requested. Output pins only, defaults to `false`.              |
| `inverted`     | `boolean` (optional)                         | Treats a low physical level as active.                                                             |

All values are logical: `true` means active, which is a high level unless `inverted` is set.

### `pin.read(): boolean`

Returns the current value of the line. On an output pin, returns the value being driven.

### `pin.write(value: boolean): void`

Drives the line. Throws on an input pin.

### `pin.readEdge(timeoutMs: number): Promise<boolean | null>`

Waits for the next edge event and resolves with the value the line changed to: `true` for a rising
edge, `false` for a falling edge. Resolves with `null` if no edge arrives within `timeoutMs`.

Rejects if the pin is an output, was created without `readEdge`, is closed, or gets closed while
waiting.

Events are queued by the kernel, so an edge that happens between two calls is returned by the next
call rather than lost.

### `pin.close(): void`

Releases the line and rejects any pending `readEdge()`. Every other method throws after `close()`.

## Default chip

When `chip` is omitted, `/dev/gpiochip0` is used, and only if its label identifies it as a Raspberry
Pi SoC GPIO controller (`pinctrl-bcm2*`). On other boards, and on a Raspberry Pi 5 with a kernel
that exposes the header GPIOs on a different chip, pass `chip` explicitly. `gpiodetect` from the
`gpiod` tools lists the chips and their labels.

## Building

The addon is cross-compiled with [`@napi-rs/cli`](https://napi.rs) and
[`cargo-zigbuild`](https://github.com/rust-cross/cargo-zigbuild), so it can be built on macOS or
Linux:

```sh
rustup target add armv7-unknown-linux-gnueabihf aarch64-unknown-linux-gnu
cargo install cargo-zigbuild   # also requires zig on PATH
npm install
npm run build
```

`npm run build` produces `index.linux-arm-gnueabihf.node` and `index.linux-arm64-gnu.node`.
`npm run build:arm` and `npm run build:arm64` build one of them.

## Roadmap

Done:

- [x] Synchronous `read()` / `write()`
- [x] Active-low lines
- [x] Edge detection as a promise, with timeout and cancellation
- [x] `arm` and `arm64` builds

GPIO:

- [X] Bias: pull-up, pull-down, disabled
- [x] Debounce period for inputs
- [ ] Switching a pin between input and output without reopening it
- [ ] Reading and writing several lines in one request
- [ ] Edge events as a stream with a callback, instead of one promise per event
- [ ] Event timestamps
- [ ] Default chip detection on boards other than Raspberry Pi
- [ ] Physical header pin numbering as an alternative to line offsets

Other interfaces:

- [ ] I²C
- [ ] SPI
- [ ] Hardware PWM
- [ ] Software PWM on any pin, for loads that tolerate jitter (LEDs, motors)

Tooling:

- [ ] Mock mode for running on a development machine
- [ ] Publishing to npm with prebuilt binaries

Out of scope: pad control (drive strength, slew rate) and buffer-based bit-banging. `rpio` does
these by writing SoC registers directly, which the GPIO character device does not expose.

## License

Licensed under either of [Apache License, Version 2.0](LICENSE-APACHE) or
[MIT license](LICENSE-MIT) at your option.
