// node tests/gamepad.js: the browser's animation frames and one standard controller, without hardware.
const assert = require('node:assert/strict'), vm = require('node:vm'), fs = require('node:fs');
const canvas = new EventTarget(), window = new EventTarget(), document = new EventTarget();
document.activeElement = canvas;
document.hasFocus = () => true;
let pads = [], frame, events = [];
const navigator = { getGamepads: () => pads };
const page = { window, document, navigator, requestAnimationFrame(f) { assert(!frame); frame = f; return 1; }, cancelAnimationFrame() { frame = null; } };
vm.runInNewContext(fs.readFileSync('host/src/gamepad.js', 'utf8'), page);
page.gamepad(canvas, (a, k) => events.push([a, k]));
function tick() { const f = frame; frame = null; f(); }
function expect(...wanted) { assert.deepEqual(events, wanted); events = []; }
function fire(target, name, gamepad) { target.dispatchEvent(Object.assign(new Event(name), { gamepad })); }

tick();
assert(!frame);
const pad = { index: 1, mapping: 'standard', connected: true, buttons: Array.from({length: 16}, () => ({pressed: false})), axes: [0, 0] };
pads = [null, pad];
fire(window, 'gamepadconnected', pad);
tick();
pads[0] = { ...pad, index: 0, buttons: [{ pressed: true }] };
for (let i = 0; i < 16; i++) {
  pad.buttons[i].pressed = true; tick(); tick();
  pad.buttons[i].pressed = false; tick();
  expect([0, 800 + i], [1, 800 + i]);
}
for (const x of [0.3, 0.6, 0.4, 0.2, -1, 0]) { pad.axes = [x, 0]; tick(); }
expect([0, 819], [1, 819], [0, 818], [1, 818]);
pad.axes = [1, -1]; tick();
fire(window, 'blur');
assert(!frame);
fire(window, 'focus'); tick();
pad.axes = [0, 0]; tick();
expect([0, 816], [0, 819], [1, 820]);
pad.axes = [0, 1]; tick();
document.hidden = true; fire(document, 'visibilitychange');
assert(!frame);
document.hidden = false; fire(document, 'visibilitychange'); tick();
pad.axes = [0, 0]; tick();
expect([0, 817], [1, 820]);
pad.buttons[0].pressed = true; tick();
pads[1] = null;
fire(window, 'gamepaddisconnected', pad); tick();
expect([0, 800], [1, 820]);
pads[0].buttons[0].pressed = false; tick();
pads[0].buttons[0].pressed = true; tick();
document.activeElement = null; fire(canvas, 'blur');
expect([0, 800], [1, 820]);
assert(!frame);
document.activeElement = canvas;
fire(canvas, 'focus'); tick();
pads[0].buttons[0].pressed = false; tick();
pads[0].buttons[0].pressed = true; tick();
pads[0] = { ...pads[0], id: 'replacement' }; tick();
expect([0, 800], [1, 820]);
pads[0].buttons[0].pressed = false;
for (const x of [0.4, 1, 0, 1]) { pads[0].axes = [x, 0]; tick(); }
fire(window, 'pagehide'); fire(window, 'pageshow'); tick();
expect([0, 819], [1, 820]);
navigator.getGamepads = () => { throw new Error('disabled'); };
fire(canvas, 'focus'); tick();
assert(!frame);
expect();
console.log('Gamepad buttons, stick, focus, visibility, disconnect, replacement and idle passed');
