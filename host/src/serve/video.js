// Only the Mac offers compressed pictures. Try the decoder before asking the
// host to allocate an encoder. With no description WebCodecs expects Annex B.
const formats = { 'td-h265':'hvc1.1.6.L153.B0', 'td-h264':'avc1.42C034' };
choose = async () => {
  if (typeof VideoDecoder === 'function') {
    for (const [name, codec] of Object.entries(formats)) {
      try { if ((await VideoDecoder.isConfigSupported({ codec, optimizeForLatency:true })).supported) return name; }
      catch (_) {}
    }
  }
  return '';
};
start = (socket, name) => {
  let decoder, pending, timer, raf = 0, active = true;
  function stop() {
    active = false;
    clearTimeout(timer);
    cancelAnimationFrame(raf);
    if (pending) pending.close();
    if (decoder && decoder.state !== 'closed') decoder.close();
  }
  function fail() {
    if (!active) return;
    stop();
    if (socket.readyState === 1) socket.send('pixels');
  }
  function draw() {
    const f = pending;
    pending = null;
    raf = 0;
    try {
      const w = f.displayWidth, h = f.displayHeight;
      if (c.width !== w || c.height !== h) {
        c.width = w; c.height = h;
        c.style.aspectRatio = w + '/' + h;
        c.style.setProperty('--a', w / h);
        c.classList.toggle('lie', w > h);
      }
      g.drawImage(f, 0, 0);
      clearTimeout(timer);
      if (socket.readyState === 1) socket.send('paint ' + f.timestamp);
    } catch (_) { fail(); }
    finally { f.close(); }
  }
  function output(f) {
    if (!active) { f.close(); return; }
    // Decode every reference picture, then present only the newest one.
    if (pending) pending.close();
    pending = f;
    if (!raf) raf = requestAnimationFrame(draw);
  }
  try {
    decoder = new VideoDecoder({output, error:fail});
    decoder.configure({codec:formats[name], optimizeForLatency:true});
    timer = setTimeout(fail, 2500);
  } catch (_) { fail(); }
  function packet(data) {
    if (!active) return;
    try {
      const v = new DataView(data);
      const timestamp = Number(v.getBigUint64(4, true));
      decoder.decode(new EncodedVideoChunk({type:v.getUint8(2) ? 'key' : 'delta', timestamp, data:new Uint8Array(data, 12)}));
    } catch (_) { fail(); }
  }
  return {stop, packet};
};
