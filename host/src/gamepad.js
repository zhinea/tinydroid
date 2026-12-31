// 800..815 follow the Standard Gamepad button order. The last four are the left stick.
function gamepad(canvas, sendKey) {
  if (!navigator.getGamepads) return { start() {}, reset() {} };
  let index = null, id, held = 0, blocked = true, frame = 0;
  const standard = p => p && p.connected && p.mapping === 'standard';
  function reset() {
    if (!blocked) sendKey(1, 820);
    held = 0;
    blocked = true;
    cancelAnimationFrame(frame);
    frame = 0;
  }
  function axis(value, i) {
    const bit = 1 << i;
    return value >= (held & bit ? 0.35 : 0.55) ? bit : 0;
  }
  function poll() {
    frame = 0;
    if (document.hidden || !document.hasFocus() || document.activeElement !== canvas) return reset();
    let pads;
    try { pads = navigator.getGamepads(); } catch { return reset(); }
    // Keep the same controller until it goes away, even if a lower slot becomes available.
    let p = index === null ? null : pads[index];
    if (!standard(p) || p.id !== id) {
      reset();
      index = null;
      p = pads.find(standard);
      if (!p) return;
    }
    index = p.index; id = p.id;
    let bits = 0;
    for (let i = 0; i < 16; i++) if (p.buttons[i]?.pressed) bits |= 1 << i;
    const [x = 0, y = 0] = p.axes;
    // A smaller threshold on the way back avoids extra presses near the edge.
    bits |= axis(-y, 16) | axis(y, 17) | axis(-x, 18) | axis(x, 19);
    if (!bits && Math.max(Math.abs(x), Math.abs(y)) < 0.35) blocked = false;
    if (!blocked && bits !== held) {
      for (let i = 0; i < 20; i++) if ((bits ^ held) & (1 << i)) sendKey(bits & (1 << i) ? 0 : 1, 800 + i);
      held = bits;
    }
    frame = requestAnimationFrame(poll);
  }
  function start() { if (!frame) frame = requestAnimationFrame(poll); }
  canvas.addEventListener('focus', start);
  canvas.addEventListener('blur', reset);
  window.addEventListener('blur', reset);
  window.addEventListener('pagehide', reset);
  window.addEventListener('pageshow', start);
  window.addEventListener('focus', start);
  document.addEventListener('visibilitychange', () => document.hidden ? reset() : start());
  window.addEventListener('gamepadconnected', start);
  window.addEventListener('gamepaddisconnected', e => { if (index === e.gamepad.index) { reset(); start(); } });
  start();
  return { start, reset };
}
