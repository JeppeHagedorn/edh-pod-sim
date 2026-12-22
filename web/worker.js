// One instance of the engine (WebAssembly, src/web.rs). {id, req} -> {id, out | err}
const enc = new TextEncoder(), dec = new TextDecoder();
let ex;
function call(req) {
  const d = enc.encode(JSON.stringify(req)), p = ex.alloc(d.length);
  new Uint8Array(ex.memory.buffer, p, d.length).set(d);
  const n = ex.run(p, d.length);
  return JSON.parse(dec.decode(new Uint8Array(ex.memory.buffer, ex.out_ptr(), n)));
}
let mod, init;
async function start() {
  ex = (await WebAssembly.instantiate(mod, {})).exports;
  return call({ init });
}
onmessage = async ({ data: { id, req, boot } }) => {
  try {
    if (boot) ({ mod, init } = boot);
    if (!ex) { const r = await start(); if (boot || r.error) return postMessage({ id, out: r, err: r.error }); }
    const out = call(req);
    postMessage({ id, out, err: out.error });
  } catch (e) {
    ex = null; // a trap leaves the instance unusable: start a new one for the next request
    postMessage({ id, err: String(e && e.message || e) });
  }
};
