"use strict";
Object.defineProperty(exports, "__esModule", { value: true });
const ferrio_1 = require("ferrio");
const outPin = Number(process.argv[2] ?? 17);
const inPin = Number(process.argv[3] ?? 27);
const chip = process.argv[4];
let failed = 0;
function check(name, ok, detail = '') {
    if (!ok)
        failed++;
    console.log(`${ok ? 'ok  ' : 'FAIL'}  ${name}${detail ? `  (${detail})` : ''}`);
}
function errorOf(fn) {
    try {
        fn();
        return null;
    }
    catch (e) {
        return String(e);
    }
}
async function rejectionOf(promise) {
    try {
        await promise;
        return null;
    }
    catch (e) {
        return String(e);
    }
}
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));
function openOutput() {
    return new ferrio_1.GPIO.Pin({ pinNumber: outPin, mode: "Output" /* GPIO.PinMode.Output */, chip });
}
function openInput(readEdge) {
    return new ferrio_1.GPIO.Pin({ pinNumber: inPin, mode: "Input" /* GPIO.PinMode.Input */, chip, readEdge });
}
async function levels(output, input) {
    output.write(true);
    await sleep(10);
    check('input follows output high', input.read() === true);
    check('output reads back its own value', output.read() === true);
    output.write(false);
    await sleep(10);
    check('input follows output low', input.read() === false);
}
async function edges(output, input) {
    const first = await input.readEdge(200);
    const second = await input.readEdge(200);
    check('queued edges arrive in order', first === true && second === false, `${first}, ${second}`);
    const started = Date.now();
    const nothing = await input.readEdge(200);
    const elapsed = Date.now() - started;
    check('timeout resolves with null', nothing === null && elapsed >= 190 && elapsed < 1000, `${nothing} after ${elapsed} ms`);
    const pending = input.readEdge(1000);
    await sleep(50);
    output.write(true);
    check('edge during wait resolves with true', (await pending) === true);
    output.write(false);
    check('falling edge resolves with false', (await input.readEdge(1000)) === false);
}
async function misuse(output, input) {
    check('write on input throws', errorOf(() => input.write(true)) !== null);
    check('readEdge on output rejects', (await rejectionOf(output.readEdge(100))) !== null);
    check('requesting a busy line throws', errorOf(() => openInput()) !== null);
    input.close();
    const plainInput = openInput();
    check('readEdge without edge detection rejects', (await rejectionOf(plainInput.readEdge(100))) !== null);
    plainInput.close();
}
async function closing() {
    const input = openInput("Both" /* GPIO.ReadEdge.Both */);
    const pending = rejectionOf(input.readEdge(10_000));
    await sleep(100);
    const started = Date.now();
    input.close();
    const reason = await pending;
    const elapsed = Date.now() - started;
    check('close rejects pending readEdge', reason !== null && elapsed < 1000, `${reason} after ${elapsed} ms`);
    check('read after close throws', errorOf(() => input.read()) !== null);
    const reopenError = errorOf(() => openInput().close());
    check('line is free right after close', reopenError === null, reopenError ?? '');
}
async function main() {
    console.log(`output GPIO ${outPin} -> input GPIO ${inPin}, chip ${chip ?? 'default'}`);
    const output = openOutput();
    const input = openInput("Both" /* GPIO.ReadEdge.Both */);
    check('pins opened', true);
    try {
        await levels(output, input);
        await edges(output, input);
        await misuse(output, input);
        await closing();
    }
    finally {
        output.close();
        input.close();
    }
    console.log(failed === 0 ? '\nall checks passed' : `\n${failed} check(s) failed`);
    process.exitCode = failed === 0 ? 0 : 1;
}
main().catch((e) => {
    console.error(e);
    process.exitCode = 1;
});
