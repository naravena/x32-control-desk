const dgram = require('node:dgram');
const http = require('node:http');
const fs = require('node:fs');
const path = require('node:path');
const net = require('node:net');

const HOST = '127.0.0.1';
const WEB_PORT = 47832;
const MIXER_PORT = 10023;
const PUBLIC_DIR = path.join(__dirname, 'public');

let oscSocket = null;
let mixer = { host: '', port: MIXER_PORT, active: false, lastSeen: null };
const channels = Array.from({ length: 32 }, (_, i) => ({
  number: i + 1,
  name: `CH ${String(i + 1).padStart(2, '0')}`,
  fader: 0.75,
  on: true,
  solo: false,
  known: { name: false, fader: false, on: false, solo: false }
}));
const clients = new Set();
let heartbeat = null;

function padOscString(value) {
  const content = Buffer.from(`${value}\0`, 'utf8');
  const paddedLength = Math.ceil(content.length / 4) * 4;
  const out = Buffer.alloc(paddedLength);
  content.copy(out);
  return out;
}

function encodeOsc(address, args = []) {
  const chunks = [padOscString(address)];
  let tags = ',';
  const values = [];
  for (const arg of args) {
    if (typeof arg === 'string') {
      tags += 's';
      values.push(padOscString(arg));
    } else if (Number.isInteger(arg)) {
      tags += 'i';
      const b = Buffer.alloc(4);
      b.writeInt32BE(arg);
      values.push(b);
    } else {
      tags += 'f';
      const b = Buffer.alloc(4);
      b.writeFloatBE(Number(arg));
      values.push(b);
    }
  }
  chunks.push(padOscString(tags), ...values);
  return Buffer.concat(chunks);
}

function readOscString(buffer, start) {
  const end = buffer.indexOf(0, start);
  if (end < 0) throw new Error('OSC string incompleto');
  const value = buffer.toString('utf8', start, end);
  return { value, next: Math.ceil((end + 1) / 4) * 4 };
}

function decodeOsc(buffer) {
  const address = readOscString(buffer, 0);
  if (!address.value.startsWith('/')) return null;
  const tagString = readOscString(buffer, address.next);
  if (!tagString.value.startsWith(',')) return { address: address.value, args: [] };
  let offset = tagString.next;
  const args = [];
  for (const tag of tagString.value.slice(1)) {
    if (tag === 'i' && offset + 4 <= buffer.length) {
      args.push(buffer.readInt32BE(offset));
      offset += 4;
    } else if (tag === 'f' && offset + 4 <= buffer.length) {
      args.push(buffer.readFloatBE(offset));
      offset += 4;
    } else if (tag === 's') {
      const value = readOscString(buffer, offset);
      args.push(value.value);
      offset = value.next;
    } else if (tag === 'T') args.push(true);
    else if (tag === 'F') args.push(false);
    else if (tag === 'N') args.push(null);
    else return { address: address.value, args };
  }
  return { address: address.value, args };
}

function emit(event, data) {
  const packet = `event: ${event}\ndata: ${JSON.stringify(data)}\n\n`;
  for (const response of clients) response.write(packet);
}

function publicState() {
  return { mixer, channels };
}

function sendOsc(address, args = []) {
  if (!oscSocket || !mixer.active) throw new Error('Conecta primero con la X32 Rack');
  const packet = encodeOsc(address, args);
  oscSocket.send(packet, mixer.port, mixer.host, (error) => {
    if (error) emit('error', { message: `No se pudo enviar OSC: ${error.message}` });
  });
}

function handleMixerPacket(buffer) {
  let message;
  try { message = decodeOsc(buffer); } catch { return; }
  if (!message) return;
  mixer.lastSeen = new Date().toISOString();
  const match = message.address.match(/^\/ch\/(\d{2})\/(?:mix\/(fader|on)|config\/name)$/);
  if (match) {
    const index = Number(match[1]) - 1;
    if (index >= 0 && index < channels.length && message.args.length) {
      const channel = channels[index];
      if (message.address.endsWith('/mix/fader')) {
        channel.fader = Math.max(0, Math.min(1, Number(message.args[0])));
        channel.known.fader = true;
      } else if (message.address.endsWith('/mix/on')) {
        channel.on = Number(message.args[0]) !== 0;
        channel.known.on = true;
      } else if (message.address.endsWith('/config/name')) {
        channel.name = String(message.args[0]).trim() || `CH ${String(index + 1).padStart(2, '0')}`;
        channel.known.name = true;
      }
      emit('state', publicState());
    }
  }
  const soloMatch = message.address.match(/^\/-stat\/solosw\/(\d{2})$/);
  if (soloMatch) {
    const index = Number(soloMatch[1]) - 1;
    if (index >= 0 && index < channels.length && message.args.length) {
      channels[index].solo = Number(message.args[0]) !== 0;
      channels[index].known.solo = true;
      emit('state', publicState());
    }
  }
  if (!match && !soloMatch) emit('state', publicState());
}

function beginHeartbeat() {
  clearInterval(heartbeat);
  if (!mixer.active) return;
  const heartbeatAndSync = () => {
    try { sendOsc('/xremote'); } catch { return; }
  };
  heartbeatAndSync();
  heartbeat = setInterval(heartbeatAndSync, 8000);
}

function closeOsc() {
  clearInterval(heartbeat);
  heartbeat = null;
  if (oscSocket) {
    try { oscSocket.close(); } catch { /* already closed */ }
  }
  oscSocket = null;
  mixer = { host: '', port: MIXER_PORT, active: false, lastSeen: null };
}

function connectToMixer(host, port) {
  if (!host || (!net.isIP(host) && !/^[a-zA-Z0-9.-]+$/.test(host))) {
    throw new Error('Introduce una IP o nombre de equipo válido.');
  }
  if (!Number.isInteger(port) || port < 1 || port > 65535) throw new Error('Puerto OSC no válido.');
  closeOsc();
  mixer = { host, port, active: true, lastSeen: null };
  oscSocket = dgram.createSocket('udp4');
  oscSocket.on('message', handleMixerPacket);
  oscSocket.on('error', (error) => emit('error', { message: `Error UDP: ${error.message}` }));
  oscSocket.bind(0, '0.0.0.0', () => {
    beginHeartbeat();
    for (let i = 0; i < channels.length; i++) {
      const n = String(i + 1).padStart(2, '0');
      setTimeout(() => {
        if (!mixer.active) return;
        try {
          sendOsc(`/ch/${n}/config/name`);
          sendOsc(`/ch/${n}/mix/fader`);
          sendOsc(`/ch/${n}/mix/on`);
          sendOsc(`/-stat/solosw/${n}`);
        } catch { /* connection may be closed while requests are queued */ }
      }, i * 18);
    }
    emit('state', publicState());
  });
}

function readBody(request) {
  return new Promise((resolve, reject) => {
    let body = '';
    request.setEncoding('utf8');
    request.on('data', chunk => { body += chunk; if (body.length > 10000) reject(new Error('Solicitud demasiado grande.')); });
    request.on('end', () => {
      try { resolve(JSON.parse(body || '{}')); } catch { reject(new Error('JSON no válido.')); }
    });
    request.on('error', reject);
  });
}

function serveFile(response, filePath) {
  const ext = path.extname(filePath);
  const types = { '.html': 'text/html; charset=utf-8', '.css': 'text/css; charset=utf-8', '.js': 'text/javascript; charset=utf-8' };
  fs.readFile(filePath, (error, content) => {
    if (error) { response.writeHead(404); response.end('No encontrado'); return; }
    response.writeHead(200, { 'Content-Type': types[ext] || 'application/octet-stream', 'Cache-Control': 'no-store' });
    response.end(content);
  });
}

const server = http.createServer(async (request, response) => {
  const url = new URL(request.url, `http://${HOST}:${WEB_PORT}`);
  if (request.method === 'GET' && url.pathname === '/api/state') {
    response.writeHead(200, { 'Content-Type': 'application/json' });
    response.end(JSON.stringify(publicState()));
    return;
  }
  if (request.method === 'GET' && url.pathname === '/events') {
    response.writeHead(200, { 'Content-Type': 'text/event-stream', 'Cache-Control': 'no-cache', Connection: 'keep-alive' });
    response.write(`event: state\ndata: ${JSON.stringify(publicState())}\n\n`);
    clients.add(response);
    request.on('close', () => clients.delete(response));
    return;
  }
  if (request.method === 'POST' && url.pathname === '/api/connect') {
    try {
      const body = await readBody(request);
      connectToMixer(String(body.host || '').trim(), Number(body.port || MIXER_PORT));
      response.writeHead(200, { 'Content-Type': 'application/json' });
      response.end(JSON.stringify({ ok: true, state: publicState() }));
    } catch (error) {
      response.writeHead(400, { 'Content-Type': 'application/json' });
      response.end(JSON.stringify({ ok: false, error: error.message }));
    }
    return;
  }
  if (request.method === 'POST' && url.pathname === '/api/disconnect') {
    closeOsc();
    emit('state', publicState());
    response.writeHead(200, { 'Content-Type': 'application/json' });
    response.end(JSON.stringify({ ok: true }));
    return;
  }
  if (request.method === 'POST' && url.pathname === '/api/control') {
    try {
      const body = await readBody(request);
      const index = Number(body.channel) - 1;
      if (!Number.isInteger(index) || index < 0 || index >= channels.length) throw new Error('Canal no válido.');
      const n = String(index + 1).padStart(2, '0');
      if (body.control === 'fader') {
        const value = Number(body.value);
        if (!Number.isFinite(value)) throw new Error('Valor de fader no válido.');
        channels[index].fader = Math.max(0, Math.min(1, value));
        channels[index].known.fader = true;
        sendOsc(`/ch/${n}/mix/fader`, [channels[index].fader]);
      } else if (body.control === 'mute') {
        channels[index].on = Boolean(body.value);
        channels[index].known.on = true;
        sendOsc(`/ch/${n}/mix/on`, [channels[index].on ? 1 : 0]);
      } else if (body.control === 'solo') {
        channels[index].solo = Boolean(body.value);
        channels[index].known.solo = true;
        sendOsc(`/-stat/solosw/${n}`, [channels[index].solo ? 1 : 0]);
      } else throw new Error('Control no reconocido.');
      emit('state', publicState());
      response.writeHead(200, { 'Content-Type': 'application/json' });
      response.end(JSON.stringify({ ok: true }));
    } catch (error) {
      response.writeHead(400, { 'Content-Type': 'application/json' });
      response.end(JSON.stringify({ ok: false, error: error.message }));
    }
    return;
  }
  if (request.method === 'GET' && url.pathname === '/') return serveFile(response, path.join(PUBLIC_DIR, 'index.html'));
  if (request.method === 'GET' && ['/app.css', '/app.js'].includes(url.pathname)) return serveFile(response, path.join(PUBLIC_DIR, url.pathname.slice(1)));
  response.writeHead(404);
  response.end('No encontrado');
});

server.listen(WEB_PORT, HOST, () => {
  console.log(`Panel X32 listo en http://${HOST}:${WEB_PORT}`);
});

process.on('SIGINT', () => { closeOsc(); server.close(() => process.exit(0)); });
process.on('SIGTERM', () => { closeOsc(); server.close(() => process.exit(0)); });
