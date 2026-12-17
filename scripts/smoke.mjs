// Exercise the release binary through CLI, stdio MCP, HTTP MCP and the dashboard.
import assert from 'node:assert/strict';
import { spawn, execFileSync } from 'node:child_process';
import { createServer } from 'node:net';
import { once } from 'node:events';
import { createInterface } from 'node:readline';
import { resolve } from 'node:path';

const binary = resolve(process.argv[2]);
const root = resolve('core/test-data/nospecs');
const base = ['--root', root];
const init = { jsonrpc: '2.0', id: 1, method: 'initialize', params: {
  protocolVersion: '2025-03-26', capabilities: {}, clientInfo: { name: 'smoke', version: '1' },
} };
const notify = { jsonrpc: '2.0', method: 'notifications/initialized' };
const report = { jsonrpc: '2.0', id: 2, method: 'tools/call', params: { name: 'report', arguments: {} } };
const checkReport = response => {
  assert.equal(response.id, 2);
  assert.equal(typeof response.result?.structuredContent, 'object', JSON.stringify(response));
};
const deadline = AbortSignal.timeout(15000);
assert.equal(typeof JSON.parse(execFileSync(binary, [...base, '--json', 'report'], { timeout: 15000 })), 'object');
console.log('CLI: OK');

const stdio = spawn(binary, [...base, '--stdio-mcp', '--no-http-mcp', '--no-ui'], { stdio: 'pipe' });
let stderr = '';
stdio.stderr.setEncoding('utf8').on('data', chunk => stderr += chunk);
const lines = createInterface({ input: stdio.stdout })[Symbol.asyncIterator]();
const send = value => stdio.stdin.write(JSON.stringify(value) + '\n');
const read = async () => {
  const line = await Promise.race([lines.next(), once(deadline, 'abort').then(() => { throw Error('stdio timed out'); })]);
  assert.equal(line.done, false, `stdio closed: ${stderr}`);
  return JSON.parse(line.value);
};
try {
  send(init);
  assert.equal((await read()).result.protocolVersion, '2025-03-26');
  send(notify);
  send(report);
  checkReport(await read());
  stdio.stdin.end();
  const [code] = await Promise.race([once(stdio, 'exit'), once(deadline, 'abort').then(() => { throw Error('stdio did not exit'); })]);
  assert.equal(code, 0, stderr);
  assert.equal((await lines.next()).done, true);
  assert.equal(stderr, '');
} finally { stdio.kill(); }
console.log('stdio MCP: OK');

const socket = createServer();
socket.listen(0, '127.0.0.1');
await once(socket, 'listening');
const port = socket.address().port;
await new Promise((ok, fail) => socket.close(error => error ? fail(error) : ok()));
const url = `http://127.0.0.1:${port}`;
const server = spawn(binary, [...base, 'serve', '--port', String(port), '--no-open'], { stdio: 'ignore' });
try {
  let info;
  for (let i = 0; i < 100; i++) {
    try { info = await fetch(url + '/api/info', { signal: AbortSignal.timeout(1000) }); break; }
    catch (error) {
      if (server.exitCode !== null || i === 99) throw error;
      await new Promise(ok => setTimeout(ok, 100));
    }
  }
  assert.ok(info.ok && (await info.json()).root);
  const dashboard = await fetch(url, { signal: AbortSignal.timeout(5000) });
  assert.ok(dashboard.ok && (await dashboard.text()).toLowerCase().includes('<html'));
  const rpc = async (message, session) => {
    const headers = { 'content-type': 'application/json', accept: 'application/json, text/event-stream' };
    if (session) headers['mcp-session-id'] = session;
    const response = await fetch(url + '/mcp', { method: 'POST', headers, body: JSON.stringify(message), signal: AbortSignal.timeout(15000) });
    if (!response.ok) throw Error(`${response.status}: ${await response.text()}`);
    return response;
  };
  const response = await rpc(init);
  const session = response.headers.get('mcp-session-id');
  assert.equal((await response.json()).result.protocolVersion, '2025-03-26');
  await rpc(notify, session);
  checkReport(await (await rpc(report, session)).json());
} finally {
  server.kill();
  if (server.exitCode === null) await once(server, 'exit');
}
console.log('HTTP MCP and dashboard: OK');
