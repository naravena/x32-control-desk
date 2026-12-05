const channelsRoot = document.querySelector('#channels');
const hostInput = document.querySelector('#host');
const portInput = document.querySelector('#port');
const connectButton = document.querySelector('#connect');
const statusRoot = document.querySelector('#status');
const statusText = statusRoot.querySelector('span');
const notice = document.querySelector('#notice');

let state = { mixer: { active: false, lastSeen: null }, channels: [] };
let isOnline = false;

const savedHost = localStorage.getItem('x32-host');
hostInput.value = savedHost || '192.168.1.113';

function esc(value) {
  return String(value).replace(/[&<>"']/g, c => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;', "'": '&#39;' }[c]));
}

function showNotice(message, error = false) {
  notice.textContent = message;
  notice.classList.toggle('error', error);
}

function setStatus() {
  statusRoot.classList.remove('online', 'waiting');
  if (!state.mixer.active) {
    statusText.textContent = 'Desconectada';
    return;
  }
  if (isOnline) {
    statusRoot.classList.add('online');
    statusText.textContent = 'Mesa respondiendo';
  } else {
    statusRoot.classList.add('waiting');
    statusText.textContent = 'Esperando respuesta';
  }
}

function render() {
  setStatus();
  channelsRoot.innerHTML = state.channels.map(channel => {
    const n = String(channel.number).padStart(2, '0');
    const enabled = state.mixer.active ? '' : 'disabled';
    const known = Object.values(channel.known || {}).some(Boolean);
    const fader = Number(channel.fader ?? 0.75);
    return `<article class="channel ${known ? 'seen' : ''}" data-channel="${channel.number}">
      <div class="channel-head"><span class="channel-index">CH ${n}</span><i class="led"></i></div>
      <div class="name" title="${esc(channel.name)}">${esc(channel.name)}</div>
      <div class="meter"><span></span></div>
      <div class="fader-area"><div class="fader-markers"><div class="scale"><span>+10</span><span>0</span><span>-10</span><span>-30</span><span>-60</span><span>−∞</span></div>
        <input class="fader" type="range" min="0" max="1" step="0.001" value="${fader}" aria-label="Fader canal ${n}" ${enabled}>
      </div><span class="value">${Math.round(fader * 100)}%</span></div>
      <div class="buttons"><button class="mute ${channel.on ? '' : 'muted'}" ${enabled} aria-pressed="${!channel.on}">MUTE</button><button class="solo ${channel.solo ? 'solo-active' : ''}" ${enabled} aria-pressed="${channel.solo}">SOLO</button></div>
    </article>`;
  }).join('');

  channelsRoot.querySelectorAll('.channel').forEach(card => {
    const channelNumber = Number(card.dataset.channel);
    const channel = state.channels[channelNumber - 1];
    const fader = card.querySelector('.fader');
    const value = card.querySelector('.value');
    let timer;
    fader.addEventListener('input', () => {
      value.textContent = `${Math.round(Number(fader.value) * 100)}%`;
      clearTimeout(timer);
      timer = setTimeout(() => sendControl(channelNumber, 'fader', Number(fader.value)), 35);
    });
    card.querySelector('.mute').addEventListener('click', () => sendControl(channelNumber, 'mute', !channel.on));
    card.querySelector('.solo').addEventListener('click', () => sendControl(channelNumber, 'solo', !channel.solo));
  });
}

async function sendControl(channel, control, value) {
  try {
    const response = await fetch('/api/control', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ channel, control, value }) });
    const result = await response.json();
    if (!response.ok) throw new Error(result.error || 'No se pudo enviar el control.');
    showNotice('Control enviado. Los cambios también se reflejarán cuando la mesa responda por OSC.');
  } catch (error) { showNotice(error.message, true); }
}

async function loadState() {
  try {
    const response = await fetch('/api/state');
    state = await response.json();
    isOnline = Boolean(state.mixer.lastSeen && Date.now() - Date.parse(state.mixer.lastSeen) < 20000);
    render();
  } catch { showNotice('No se encuentra el servicio local. Cierra y vuelve a abrir la aplicación.', true); }
}

connectButton.addEventListener('click', async () => {
  const host = hostInput.value.trim();
  const port = Number(portInput.value);
  connectButton.disabled = true;
  connectButton.textContent = 'Conectando…';
  try {
    const response = await fetch('/api/connect', { method: 'POST', headers: { 'Content-Type': 'application/json' }, body: JSON.stringify({ host, port }) });
    const result = await response.json();
    if (!response.ok) throw new Error(result.error || 'No se pudo iniciar OSC.');
    localStorage.setItem('x32-host', host);
    state = result.state;
    isOnline = false;
    showNotice('OSC iniciado. Esperando respuesta de la X32 Rack; si no responde, comprueba la IP y que ambos equipos estén en la misma red.');
    render();
  } catch (error) { showNotice(error.message, true); }
  finally { connectButton.disabled = false; connectButton.textContent = 'Conectar'; }
});

const events = new EventSource('/events');
events.addEventListener('state', event => {
  state = JSON.parse(event.data);
  isOnline = Boolean(state.mixer.lastSeen && Date.now() - Date.parse(state.mixer.lastSeen) < 20000);
  render();
});
events.addEventListener('error', event => {
  if (event.data) {
    try { showNotice(JSON.parse(event.data).message, true); } catch { /* native EventSource reconnect */ }
  }
});

loadState();
setInterval(() => {
  if (state.mixer.active && state.mixer.lastSeen) {
    const nowOnline = Date.now() - Date.parse(state.mixer.lastSeen) < 20000;
    if (nowOnline !== isOnline) { isOnline = nowOnline; setStatus(); }
  }
}, 2000);
