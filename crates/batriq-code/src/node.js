// Lets the editor stop a program of Node where he asked: speaks as debuggers do on one side, and with Node's own inspector on the other.
const { spawn } = require('node:child_process');
const path = require('node:path');
const { pathToFileURL, fileURLToPath } = require('node:url');
let seq = 1, buf = Buffer.alloc(0), child, ws, id = 1, frames = [], ended = false, wanted = {}, first = true;
const waiting = new Map(), scripts = new Map(), handles = [], pending = [];
const send = m => {
  const s = JSON.stringify({ seq: seq++, ...m });
  process.stdout.write(`Content-Length: ${Buffer.byteLength(s)}\r\n\r\n${s}`);
};
const event = (event, body) => send({ type: 'event', event, body });
const ask = (method, params = {}) => new Promise((ok, no) => {
  if (!ws || ws.readyState !== 1) return no(new Error('not running'));
  waiting.set(id, [ok, no]);
  ws.send(JSON.stringify({ id: id++, method, params }));
});
const words = o => o.type === 'string' ? JSON.stringify(o.value) : o.unserializableValue ?? (o.value !== undefined ? String(o.value) : o.description ?? o.type);
const variable = (name, o) => ({ name, value: words(o), type: o.type, variablesReference: o.objectId ? handles.push(o.objectId) : 0 });
const own = url => url.startsWith('file:') ? fileURLToPath(url) : url;
const same = (a, b) => path.normalize(a).toLowerCase() === path.normalize(b).toLowerCase();
async function put(file) {
  const w = wanted[file];
  for (const b of w.set.splice(0)) await ask('Debugger.removeBreakpoint', { breakpointId: b }).catch(() => {});
  const out = [];
  for (const l of w.lines) {
    const esc = s => s.replace(/[.*+?^${}()|[\]\\]/g, '\\$&');
    // the disk may be called by a small or a large letter
    const url = pathToFileURL(file).href, urlRegex = '^' + esc(url).replace(/^file:\/\/\/([a-z])/i, (_, d) => `file:///[${d.toLowerCase()}${d.toUpperCase()}]`) + '$|^' + esc(file).replace(/^([a-z])/i, (_, d) => `[${d.toLowerCase()}${d.toUpperCase()}]`) + '$';
    const r = await ask('Debugger.setBreakpointByUrl', { lineNumber: l - 1, urlRegex }).catch(() => null);
    if (r) w.set.push(r.breakpointId);
    out.push({ verified: !!r, line: r?.locations[0] ? r.locations[0].lineNumber + 1 : l });
  }
  return out;
}
function heard(m) {
  if (m.id) {
    const w = waiting.get(m.id);
    waiting.delete(m.id);
    if (w) m.error ? w[1](new Error(m.error.message)) : w[0](m.result);
    return;
  }
  const p = m.params;
  if (m.method === 'Debugger.scriptParsed') scripts.set(p.scriptId, p.url);
  else if (m.method === 'Debugger.paused') {
    // the first stop is only so that his own are known before anything runs
    if (first) { first = false; ask('Debugger.resume'); return; }
    frames = p.callFrames;
    handles.length = 0;
    const reason = p.hitBreakpoints?.length ? 'breakpoint' : p.reason === 'exception' || p.reason === 'promiseRejection' ? 'exception' : 'step';
    event('stopped', { reason, threadId: 1, allThreadsStopped: true, text: reason === 'exception' ? p.data?.description : undefined });
  } else if (m.method === 'Debugger.resumed') event('continued', { threadId: 1 });
  else if (m.method === 'Runtime.executionContextDestroyed') ws.close();
}
function end(code) {
  if (ended) return;
  ended = true;
  event('exited', { exitCode: code ?? 1 });
  event('terminated', {});
}
function launch(a) {
  return new Promise((ok, no) => {
    child = spawn(process.execPath, ['--inspect-brk=127.0.0.1:0', ...(a.runtimeArgs ?? []), a.program, ...(a.args ?? [])], { cwd: a.cwd, stdio: ['ignore', 'pipe', 'pipe'] });
    child.on('error', no);
    child.on('exit', c => { end(c); no(new Error('ended')); });
    child.stdout.on('data', d => event('output', { category: 'stdout', output: d.toString() }));
    let head = '';
    child.stderr.on('data', d => {
      let s = d.toString();
      if (!ws) {
        head += s;
        const at = /Debugger listening on (ws:\S+)/.exec(head);
        if (!at) return;
        ws = new WebSocket(at[1]);
        ws.onmessage = e => heard(JSON.parse(e.data));
        ws.onerror = () => no(new Error('no inspector'));
        ws.onopen = async () => {
          await ask('Runtime.enable');
          await ask('Debugger.enable');
          await ask('Debugger.setPauseOnExceptions', { state: 'uncaught' });
          ok();
        };
        return;
      }
      s = s.replace(/^(Debugger (listening|attached|ending).*|For help, see: https:\/\/nodejs\.org.*|Waiting for the debugger to disconnect.*)\r?\n/gm, '');
      if (s) event('output', { category: 'stderr', output: s });
    });
  });
}
const on = {
  initialize: () => ({ supportsConfigurationDoneRequest: true, supportsEvaluateForHovers: true }),
  launch: async a => {
    if (typeof WebSocket === 'undefined') throw new Error('Node 22 or newer is needed');
    await launch(a);
    event('initialized', {});
  },
  setBreakpoints: async a => {
    const f = a.source.path;
    (wanted[f] ??= { set: [] }).lines = a.breakpoints.map(b => b.line);
    return { breakpoints: await put(f) };
  },
  configurationDone: () => ask('Runtime.runIfWaitingForDebugger').then(() => {}),
  threads: () => ({ threads: [{ id: 1, name: 'main' }] }),
  stackTrace: () => ({
    stackFrames: frames.map((f, i) => {
      const p = own(scripts.get(f.location.scriptId) ?? '');
      // what node itself does before and after is not his
      if (i && !path.isAbsolute(p)) return null;
      return { id: i + 1, name: f.functionName || '(top)', line: f.location.lineNumber + 1, column: (f.location.columnNumber ?? 0) + 1, source: { name: path.basename(p), path: p } };
    }).filter(Boolean),
  }),
  scopes: a => ({
    scopes: (frames[a.frameId - 1]?.scopeChain ?? []).filter(s => s.type !== 'global').map(s => ({ name: s.type, variablesReference: handles.push(s.object.objectId), expensive: false })),
  }),
  variables: async a => {
    const r = await ask('Runtime.getProperties', { objectId: handles[a.variablesReference - 1], ownProperties: true, generatePreview: false });
    return { variables: r.result.filter(v => v.value).slice(0, 200).map(v => variable(v.name, v.value)) };
  },
  evaluate: async a => {
    const f = frames[a.frameId - 1];
    const r = await (f ? ask('Debugger.evaluateOnCallFrame', { callFrameId: f.callFrameId, expression: a.expression }) : ask('Runtime.evaluate', { expression: a.expression }));
    if (r.exceptionDetails) throw new Error(r.exceptionDetails.exception?.description?.split('\n')[0] ?? 'error');
    const v = variable('', r.result);
    return { result: v.value, variablesReference: v.variablesReference };
  },
  continue: () => ask('Debugger.resume').then(() => ({ allThreadsContinued: true })),
  next: () => ask('Debugger.stepOver').then(() => {}),
  stepIn: () => ask('Debugger.stepInto').then(() => {}),
  stepOut: () => ask('Debugger.stepOut').then(() => {}),
  pause: () => ask('Debugger.pause').then(() => {}),
  disconnect: () => { child?.kill(); setTimeout(() => process.exit(0), 50); },
};
async function take(m) {
  const back = x => send({ type: 'response', request_seq: m.seq, command: m.command, ...x });
  try {
    const f = on[m.command];
    if (!f) throw new Error('not here');
    back({ success: true, body: await f(m.arguments ?? {}) ?? {} });
  } catch (e) {
    back({ success: false, message: String(e.message) });
  }
}
process.stdin.on('data', d => {
  buf = Buffer.concat([buf, d]);
  for (;;) {
    const h = buf.indexOf('\r\n\r\n');
    if (h < 0) return;
    const n = +/length: (\d+)/i.exec(buf.subarray(0, h))[1];
    if (buf.length < h + 4 + n) return;
    const m = JSON.parse(buf.subarray(h + 4, h + 4 + n));
    buf = buf.subarray(h + 4 + n);
    take(m);
  }
});
process.stdin.on('end', () => { child?.kill(); process.exit(0); });
