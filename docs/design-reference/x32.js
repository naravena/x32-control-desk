(() => {
  'use strict'

  const colorSet = ['#d78b4a','#b95c68','#bda94b','#6389bb','#6389bb','#56a28d','#56a28d','#bda94b','#8e77b8','#8e77b8','#588eaf','#588eaf','#62a46e','#62a46e','#62a46e','#87909a']
  const channelNames = ['Kick In','Snare Top','Hi-Hat','Rack Tom','Floor Tom','Overhead L','Overhead R','Bass DI','Guitar 1','Guitar 2','Keys L','Keys R','Vocal 1','Vocal 2','Vocal 3','Talkback','Playback L','Playback R','Drum Room','Acoustic','Choir L','Choir R','Spare 1','Spare 2','Spare 3','Spare 4','Spare 5','Spare 6','Spare 7','Spare 8','Spare 9','Spare 10']
  const initialLevels = [-5.5,-3,-12,-8,-9,-10,-11,-2,-6,-9,-8,-8,-4,-7,-8,-15]
  const channels = channelNames.map((name,index) => ({name,type:'CH',source:`IN ${String(index+1).padStart(2,'0')}`,color:colorSet[index] || '#727b86',level:initialLevels[index] ?? -6,pan:index<6?-.25:index===10?-.3:index===11?.3:0,mute:false,solo:false}))
  for(let i=0;i<8;i++) channels.push({name:`Aux ${i+1}`,type:'AUX',source:'AUX',color:'#738794',level:-8,pan:0,mute:false,solo:false})
  for(let i=0;i<8;i++) channels.push({name:`FX ${i+1}`,type:'FX RTN',source:'FX RTN',color:'#8a71ad',level:-10,pan:0,mute:false,solo:false})

  const sceneNames = ['Soundcheck','Doors open','Support band','Headliner','Acoustic set','Encore','Walk-in','Intermission','Speech','Load-in','Rehearsal','Default']
  const fxAlgorithms = ['Hall Reverb','Stereo Delay','Vintage Room','Graphic EQ','Dual Chorus','Plate Reverb','Combinator','Empty']
  const state = {
    view:'Mixer', bank:0, sendMode:false, target:1, master:-5.5, masterMute:false,
    theme:'dark', density:'Standard', status:'DEMO connected', scene:0, channel:0,
    fx:fxAlgorithms.map((name,index)=>({name,enabled:index<4,mix:index<4?35:100})),
    routingTab:'Inputs', routingSource:Array.from({length:16},(_,index)=>`CH ${String(index+1).padStart(2,'0')}`),
    phantom:false, recording:false, talkback:false, oscillator:false, confirm:null, toastTimer:null,
  }

  const $ = (selector,root=document) => root.querySelector(selector)
  const $$ = (selector,root=document) => [...root.querySelectorAll(selector)]
  const esc = value => String(value).replace(/[&<>"']/g,char=>({'&':'&amp;','<':'&lt;','>':'&gt;','"':'&quot;',"'":'&#39;'}[char]))
  const formatDb = value => value <= -59.5 ? '-∞' : `${value > 0 ? '+' : ''}${Number(value).toFixed(1)}`
  const bankLabel = ['Inputs 1–8','Inputs 9–16','Inputs 17–24','Inputs 25–32','Aux 1–8','FX Returns 1–8']
  const statusClass = () => state.status === 'DEMO connected' ? '' : state.status === 'Connecting' ? 'connecting' : state.status === 'No response' ? 'no-response' : 'disconnected'
  const setStatus = value => {
    state.status = value
    const text = value === 'DEMO connected' ? 'DEMO CONNECTED' : value.toUpperCase()
    $('#topStatus').textContent = text
    $('#sideStatus').textContent = value === 'DEMO connected' ? 'Demo session' : value
    $('#footerStatus').textContent = value === 'DEMO connected' ? 'DEMO' : value.toUpperCase()
    $('#statusSelect').value = value
    $$('.status-light').forEach(light => light.className = `status-light ${statusClass()}`)
  }

  const meter = (db=-12,vertical=false) => {
    const on = Math.max(1,Math.min(18,Math.round((db+48)/2.8)))
    const bars = Array.from({length:18},(_,index)=>`<span class="${index<on?(index>14?'hot':index>11?'warm':'on'):''}"></span>`).join('')
    return `<div class="meter ${vertical?'vertical':''}" aria-label="Simulated level ${formatDb(db)} dB">${bars}</div>`
  }

  function fader(value,index,type='channel') {
    const percent = Math.max(4,Math.min(96,((value+60)/66)*100))
    return `<div class="fader-zone"><div class="fader-scale"><span>+10</span><span>0</span><span>−10</span><span>−30</span><span>−∞</span></div><div class="fader-track"><div class="fader-rail"></div><div class="fader-zero"></div><div class="fader-fill" style="height:${percent}%"></div><input class="fader-range" aria-label="${type==='master'?'Master':'Channel'} fader level" type="range" min="-60" max="6" step="0.5" value="${value}" data-level-index="${index}" data-level-type="${type}"><div class="fader-cap" style="bottom:${percent}%"><i></i></div></div></div>`
  }

  function channelTile(channel,index) {
    const db = Math.max(-45,Math.min(-8,channel.level-(index%4)*1.6))
    const number = index<32?index+1:index<40?index-31:index-39
    return `<article class="channel-tile ${channel.mute?'is-muted':''}">
      <div class="channel-topline"><span>${channel.type} ${String(number).padStart(2,'0')}</span><button class="icon-button" aria-label="More options for ${esc(channel.name)}" data-action="channel-options" data-index="${index}">...</button></div>
      <div class="scribble" style="--channel-color:${channel.color}"><button class="scribble-name" data-action="select-channel" data-index="${index}">${esc(channel.name)}</button><span class="scribble-source">${channel.source}</span></div>
      <div class="channel-meter-row">${meter(db)}<span class="meter-value">${formatDb(db)}</span></div>
      <div class="fader-readout"><span>${state.sendMode?'SEND':'LEVEL'}</span><output class="db">${formatDb(channel.level)}</output></div>
      ${fader(channel.level,index)}
      <div class="pan-control"><span>L</span><input aria-label="${esc(channel.name)} pan" type="range" min="-1" max="1" step="0.01" value="${channel.pan}" data-pan-index="${index}"><span>R</span></div>
      <div class="channel-actions"><button class="${channel.mute?'active-mute':''}" data-action="mute" data-index="${index}">MUTE</button><button class="${channel.solo?'active-solo':''}" data-action="solo" data-index="${index}">SOLO</button></div>
    </article>`
  }

  function masterStrip() {
    return `<aside class="master-strip"><div class="master-head"><span>MAIN</span><button class="icon-button" aria-label="Master options" data-action="toast" data-message="Main L/R output">...</button></div><div class="master-label"><span class="master-badge">LR</span><strong>Main L/R</strong><small>STEREO BUS</small></div><div class="channel-meter-row">${meter(-7)}<span class="meter-value">−7.0</span></div><div class="master-readout"><span>LEVEL</span><output>${formatDb(state.master)} <small>dB</small></output></div>${fader(state.master,0,'master')}<button class="master-toggle" data-action="toast" data-message="Stereo linked">STEREO LINK</button><button class="master-mute ${state.masterMute?'active-mute':''}" data-action="master-mute">MUTE</button><div class="master-bottom">${meter(-8)}<span>MONO/C</span><span class="bus-chip">−∞ dB</span></div></aside>`
  }

  function mixerView() {
    const first = state.bank*8
    const targetOptions = Array.from({length:16},(_,i)=>`<option value="${i+1}" ${state.target===i+1?'selected':''}>Mix Bus ${String(i+1).padStart(2,'0')}</option>`).join('')
    const channelsMarkup = channels.slice(first,first+8).map((channel,offset)=>channelTile(channel,first+offset)).join('')
    const muteGroups = Array.from({length:6},(_,i)=>`<button class="bus-chip" data-action="bus-toggle">M${i+1}</button>`).join('')
    const dcas = Array.from({length:8},(_,i)=>`<button class="bus-chip dca-chip" data-action="bus-toggle">DCA ${i+1}</button>`).join('')
    const buses = Array.from({length:16},(_,i)=>`<button class="bus-chip ${state.sendMode&&state.target===i+1?'selected':''}" data-action="select-bus" data-bus="${i+1}">${i+1}</button>`).join('')
    return `<div class="mixer-toolbar"><div class="bank-controls"><button aria-label="Previous bank" data-action="bank-prev">‹</button><button class="bank-name" data-action="bank-next">${bankLabel[state.bank]} v</button><button aria-label="Next bank" data-action="bank-next">›</button><span class="channel-count">${first+1}–${first+8} <span>of 48</span></span></div><div class="toolbar-right"><label class="sof-switch"><input type="checkbox" data-action="sof-check" ${state.sendMode?'checked':''}><span>Sends on Fader</span></label>${state.sendMode?`<label class="mix-target">TO <select data-action="target">${targetOptions}</select></label>`:''}<button class="control-button" data-action="toast" data-message="${state.sendMode?'Pre Fader':'Pan'} mode">${state.sendMode?'Pre Fader':'Pan'}v</button><button class="control-button" data-action="toast" data-message="Mixer view options">Viewv</button></div></div>
      <div class="send-banner" ${state.sendMode?'':'hidden'}><span class="send-icon">BUS</span><div><b>SENDS ON FADER</b><span>Channel faders control sends to <strong>Mix Bus ${String(state.target).padStart(2,'0')}</strong></span></div><button class="banner-close" data-action="toggle-sof" aria-label="Exit sends on fader">×</button></div>
      <div class="console-area"><div class="channel-bank">${channelsMarkup}</div>${masterStrip()}</div>
      <div class="bottom-bus-bar"><div class="bus-group"><span class="bus-label">MUTE GROUPS</span>${muteGroups}</div><div class="bus-group"><span class="bus-label">DCA</span>${dcas}</div><div class="bus-group bus-spacer"><span class="bus-label">MIX BUS</span>${buses}</div></div>`
  }

  function channelStripView() {
    const channel = channels[state.channel]
    const eq = `<div class="panel eq-section"><h3>4-BAND PARAMETRIC EQ <span class="sim-tag">SIMULATED</span></h3><div class="eq-graph"><svg viewBox="0 0 640 200" preserveAspectRatio="none" role="img" aria-label="Simulated EQ curve, not measured audio"><path class="eq-area" d="M0 128 C70 128 90 120 135 118 C175 115 184 155 230 154 C280 153 302 98 346 94 C400 88 415 118 468 119 C520 121 555 86 640 94 L640 200 L0 200Z"></path><path class="eq-line" d="M0 128 C70 128 90 120 135 118 C175 115 184 155 230 154 C280 153 302 98 346 94 C400 88 415 118 468 119 C520 121 555 86 640 94"></path><circle class="eq-point" cx="135" cy="118" r="6"></circle><circle class="eq-point" cx="230" cy="154" r="6"></circle><circle class="eq-point" cx="346" cy="94" r="6"></circle><circle class="eq-point" cx="555" cy="88" r="6"></circle></svg><div class="eq-labels"><span>20 Hz</span><span>100</span><span>1 kHz</span><span>10 kHz</span><span>20 kHz</span></div></div><p class="muted-note">EQ curve and RTA are simulated; no audio is measured.</p><div class="band-tabs">${['LOW','LO MID','HI MID','HIGH'].map((name,i)=>`<button class="${(state.band||0)===i?'selected':''}" data-action="band" data-band="${i}">${name}<small>${['80 Hz','250 Hz','2.4 kHz','8 kHz'][i]}</small></button>`).join('')}</div><div class="eq-controls"><label>Frequency <strong>${['80 Hz','250 Hz','2.4 kHz','8 kHz'][state.band||0]}</strong><input type="range" min="20" max="20000" value="${[80,250,2400,8000][state.band||0]}" data-action="eq-slider"></label><label>Gain <strong>${['+1.5','−2.0','+3.0','+1.0'][state.band||0]} dB</strong><input type="range" min="-15" max="15" value="${[1.5,-2,3,1][state.band||0]}" data-action="eq-slider"></label><label>Q <strong>1.2</strong><input type="range" min="0.3" max="10" value="1.2" data-action="eq-slider"></label></div></div>`
    return `<div class="detail-view"><div class="detail-heading"><div><span class="eyebrow">INPUT CHANNEL ${String(state.channel+1).padStart(2,'0')}</span><h1 class="detail-title">${esc(channel.name)}</h1><p>${esc(channel.source)} · Preamp available · Stereo link off</p></div><button class="button primary" data-action="channel-next">Select inputv</button></div><div class="detail-grid"><section class="panel"><h3>PREAMP</h3><label>Gain <strong>+24.0 dB</strong></label><input type="range" min="0" max="60" value="24"><label>Trim <strong>0.0 dB</strong></label><input type="range" min="-18" max="18" value="0"><button class="button full" data-action="phantom">+48 V <span>${state.phantom?'On':'Off'}</span></button><button class="button full" data-action="polarity">Ø Polarity <span>Normal</span></button></section><section class="panel"><h3>FILTER & DYNAMICS</h3><div class="control-row"><span>Low Cut</span><strong>80 Hz</strong><button class="mini-switch on" data-action="switch">ON</button></div><input type="range" min="20" max="400" value="80"><div class="control-row"><span>Gate</span><strong>−42 dB</strong><button class="mini-switch on" data-action="switch">ON</button></div><div class="control-row"><span>Compressor</span><strong>3.0:1</strong><button class="mini-switch on" data-action="switch">ON</button></div><div class="control-row"><span>Attack / Release</span><strong>10 / 80 ms</strong></div></section>${eq}</div><div class="snippet-bar"><span>CHANNEL CONTROLS</span><button class="button" data-action="switch">Inserts · Off</button><button class="button" data-action="switch">Stereo link · Off</button><button class="button" data-action="switch">Sends · Pre EQ</button><button class="button" data-action="switch">Tap point · Post EQ</button></div></div>`
  }

  function fxRackView() {
    const cards = state.fx.map((fx,index)=>`<article class="fx-card"><div class="fx-head"><span class="fx-slot">SLOT ${String(index+1).padStart(2,'0')}</span><button class="mini-switch ${fx.enabled?'on':''}" data-action="fx-toggle" data-index="${index}">${fx.enabled?'ON':'BYPASS'}</button></div><select data-action="fx-algorithm" data-index="${index}">${fxAlgorithms.map(name=>`<option ${fx.name===name?'selected':''}>${name}</option>`).join('')}</select><div class="fx-route"><strong>${index<4?'SEND':'INSERT'}</strong><span>${index<4?`Bus ${index+1} → FX ${index+1}`:`Ch ${index+1} → Main L/R`}</span></div><div class="fx-meter">${meter(-12+index)}<small>IN</small>${meter(-14+index)}<small>OUT</small></div><label class="fx-mix">Mix<input type="range" min="0" max="100" value="${fx.mix}" data-action="fx-mix" data-index="${index}"><output>${fx.mix}%</output></label></article>`).join('')
    return `<div class="detail-view"><div class="detail-heading"><div><span class="eyebrow">EFFECTS PROCESSING</span><h1 class="detail-title">FX Rack</h1><p>8 stereo effect engines · simulated processing</p></div><button class="button primary" data-action="toast" data-message="All eight FX slots are in use">＋ Add effect</button></div><div class="fx-grid">${cards}</div></div>`
  }

  function routingView() {
    const tabs=['Inputs','Outputs','User Out','AES50 A','AES50 B','Card','XLR Out','Aux Out','P16']
    const rows=Array.from({length:16},(_,index)=>`<div class="routing-row"><strong>${state.routingTab==='Inputs'?`Local ${index+1}`:`${state.routingTab} ${String(index+1).padStart(2,'0')}`}</strong><select data-route-index="${index}">${[`CH ${String(index+1).padStart(2,'0')}`,`AES50 A ${index+1}`,`AES50 B ${index+1}`,`Card ${index+1}`,`Aux ${index+1}`].map(name=>`<option ${state.routingSource[index]===name?'selected':''}>${name}</option>`).join('')}</select><select><option>Analog</option><option>Pre EQ</option><option>Post EQ</option><option>Pre Fader</option><option>Post Fader</option></select><button class="button" data-action="polarity">Ø</button></div>`).join('')
    return `<div class="detail-view"><div class="detail-heading"><div><span class="eyebrow">SIGNAL PATCHING</span><h1 class="detail-title">Routing</h1><p>Input sources · output destinations · user routing</p></div><button class="button primary" data-action="confirm-routing">Apply changes</button></div><div class="routing-tabs">${tabs.map(tab=>`<button class="${state.routingTab===tab?'selected':''}" data-action="routing-tab" data-tab="${tab}">${tab}</button>`).join('')}</div><div class="routing-table"><div class="routing-row head"><span>DESTINATION</span><span>SOURCE</span><span>TAP POINT</span><span>POLARITY</span></div>${rows}</div></div>`
  }

  function showControlView() {
    const scenes=sceneNames.map((name,index)=>`<button class="scene-row ${state.scene===index?'selected':''}" data-action="scene-select" data-scene="${index}"><span class="scene-number">${String(index+1).padStart(2,'0')}</span><span class="scene-row-main"><strong>${esc(name)}</strong><small>${state.scene===index?'Active scene':`Updated ${index+1} min ago`}</small></span><i></i></button>`).join('')
    const cues=sceneNames.slice(0,5).map((name,index)=>`<div class="cue-row"><span>${String(index+1).padStart(2,'0')}</span><strong>${esc(name)}</strong><button data-action="recall-scene" data-scene="${index}">${index===state.scene?'ACTIVE':'GO'}</button></div>`).join('')
    return `<div class="detail-view"><div class="detail-heading"><div><span class="eyebrow">SHOW MANAGEMENT</span><h1 class="detail-title">Show Control</h1><p>Scenes, snippets, cue list and recall protection</p></div><div><button class="button" data-action="toast" data-message="Undo is simulated">↶ Undo</button><button class="button primary" data-action="save-scene">Save scene</button></div></div><div class="scene-layout"><section class="panel"><h3>SCENES · 100</h3><div class="scene-list">${scenes}</div></section><section class="panel"><h3>CUE LIST</h3>${cues}<button class="button primary full" data-action="go-next">▶ GO NEXT</button><div class="recall-safes"><h3>RECALL SAFES</h3>${['Inputs','Outputs','Routing','Effects','DCA / Mute'].map((name,index)=>`<label>${name}<input type="checkbox" ${index===2||index===3?'checked':''}></label>`).join('')}</div></section></div><div class="snippet-bar"><span>SNIPPETS</span>${['Vocal FX','Band mute','FX reset','Talkback'].map(name=>`<button class="button" data-action="toast" data-message="${name} snippet recalled (demo)">${name}</button>`).join('')}<button class="button add-button" data-action="toast" data-message="Snippet editor (demo)">＋ Add snippet</button></div></div>`
  }

  function setupView() {
    return `<div class="detail-view"><div class="detail-heading"><div><span class="eyebrow">CONSOLE CONFIGURATION</span><h1 class="detail-title">Setup</h1><p>Connection, utilities, recording and system diagnostics</p></div><button class="button" data-action="toast" data-message="Setup help">ⓘ Help</button></div><div class="setup-grid">
      <section class="panel"><h3>OSC CONNECTION</h3><div class="connection-status"><i class="status-light ${statusClass()}"></i>${esc(state.status.toUpperCase())}<small>No real OSC connection</small></div><label>Console IP<input type="text" value="192.168.1.64"></label><label>OSC Port<input type="text" value="10023"></label><button class="button primary full" data-action="sim-connect">Connect (simulated)</button><p class="muted-note">No network packets are sent from this demo.</p></section>
      <section class="panel"><h3>TALKBACK</h3><div class="control-row"><span>Talkback A</span><button class="mini-switch ${state.talkback?'on':''}" data-action="talkback">${state.talkback?'ON':'OFF'}</button></div><label>Source<select><option>Local 16</option><option>Aux 1</option></select></label><div class="control-row"><span>Destination</span><strong>Mix Bus 1–16</strong></div><input type="range" min="-60" max="0" value="-10"></section>
      <section class="panel"><h3>OSCILLATOR</h3><label>Waveform<select><option>Pink Noise</option><option>White Noise</option><option>Sine Wave</option></select></label><div class="control-row"><span>Frequency / Level</span><strong>1 kHz · −36 dB</strong></div><input type="range" min="-60" max="0" value="-36"><button class="mini-switch ${state.oscillator?'on':''}" data-action="oscillator">${state.oscillator?'ON':'OFF'}</button></section>
      <section class="panel"><h3>USB RECORDER</h3><div class="control-row"><span><i class="record-light ${state.recording?'recording':''}"></i> ${state.recording?'Recording demo':'Stopped'}</span><strong class="metric">00:00:00</strong></div><div class="recorder-actions"><button class="button ${state.recording?'primary':''}" data-action="record">${state.recording?'■ Stop':'▶ Record'}</button><button class="button" data-action="stop-record">■ Stop</button></div><p class="muted-note">Simulated transport only · no audio is written.</p></section>
      <section class="panel"><h3>USB / DAW INTERFACE</h3><div class="control-row"><span>Card mode</span><strong>32 in / 32 out</strong></div><select><option>32 in / 32 out</option><option>16 in / 16 out</option></select><div class="control-row"><span>Clock source</span><strong>Internal · 48 kHz</strong></div></section>
      <section class="panel"><h3>SYSTEM DIAGNOSTICS</h3><div class="control-row"><span>Connection</span><strong>${esc(state.status.toUpperCase())}</strong></div><div class="control-row"><span>Audio engine</span><strong>Simulated</strong></div><div class="control-row"><span>Latency</span><strong>Not measured</strong></div><div class="control-row"><span>Firmware</span><strong>X32 · 4.09 (sample)</strong></div></section>
    </div></div>`
  }

  function render() {
    const heading=$('#viewHeading')
    const content=$('#viewContent')
    const viewTitles={'Mixer':'Mixer','Channel Strip':'Channel Strip','FX Rack':'FX Rack','Routing':'Routing','Show Control':'Show Control','Setup':'Setup'}
    $$('.nav-item').forEach(button=>button.classList.toggle('selected',button.dataset.view===state.view))
    $$('.subnav-item').forEach(button=>button.classList.toggle('selected',button.dataset.view===state.view))
    $('#subnav').hidden=state.view==='Mixer'
    if(state.view==='Mixer') {
      heading.innerHTML=`<div><span class="eyebrow">LIVE MIXING</span><h1>Mixer</h1></div><div class="heading-right"><span class="demo-pill"><i></i> DEMO · SIMULATED DATA</span><label class="control-button density-control">DENSITY <select id="densityMain"><option ${state.density==='Compact'?'selected':''}>Compact</option><option ${state.density==='Standard'?'selected':''}>Standard</option><option ${state.density==='Touch'?'selected':''}>Touch</option></select></label></div>`
      content.innerHTML=mixerView()
    } else {
      heading.hidden=true
      content.innerHTML=state.view==='Channel Strip'?channelStripView():state.view==='FX Rack'?fxRackView():state.view==='Routing'?routingView():state.view==='Show Control'?showControlView():setupView()
    }
    if(state.view==='Mixer') heading.hidden=false
    $('#consoleApp').className=`console-app density-${state.density.toLowerCase()}`
    if(state.theme==='light') $('#consoleApp').classList.add('theme-light')
    $('#activeSceneTop').textContent=sceneNames[state.scene]
    $('#sofTop').classList.toggle('active',state.sendMode)
    $('#sofState').textContent=state.sendMode?'ON':'OFF'
  }

  function showToast(message) {
    const toast=$('#toast')
    toast.textContent=message
    toast.classList.add('show')
    clearTimeout(state.toastTimer)
    state.toastTimer=setTimeout(()=>toast.classList.remove('show'),2200)
  }

  function confirmAction(title,text,action,label) {
    state.confirm=action
    $('#confirmTitle').textContent=title
    $('#confirmText').textContent=text
    $('#confirmAction').textContent=label
    $('#confirmDialog').showModal()
  }

  function navigate(view) {
    state.view=view
    render()
  }

  document.addEventListener('click',event=>{
    const button=event.target.closest('[data-action],[data-nav]')
    if(!button)return
    const action=button.dataset.action
    const index=Number(button.dataset.index)
    if(action==='nav'||button.dataset.nav){navigate(button.dataset.view||button.dataset.nav);return}
    if(action==='bank-prev'){state.bank=Math.max(0,state.bank-1);render();return}
    if(action==='bank-next'){state.bank=(state.bank+1)%6;render();return}
    if(action==='toggle-sof'){state.sendMode=!state.sendMode;state.view='Mixer';render();return}
    if(action==='mute'){channels[index].mute=!channels[index].mute;render();return}
    if(action==='solo'){channels[index].solo=!channels[index].solo;render();return}
    if(action==='master-mute'){state.masterMute=!state.masterMute;render();return}
    if(action==='bus-toggle'){button.classList.toggle('selected');return}
    if(action==='select-bus'){state.target=Number(button.dataset.bus);state.sendMode=true;render();return}
    if(action==='select-channel'){state.channel=index;state.view='Channel Strip';render();return}
    if(action==='channel-options'){showToast(`Channel ${channels[index].name}`);return}
    if(action==='toggle-menu'){$('#overflowMenu').hidden=!$('#overflowMenu').hidden;return}
    if(action==='theme'){state.theme=state.theme==='dark'?'light':'dark';document.documentElement.classList.toggle('theme-light',state.theme==='light');render();return}
    if(action==='band'){state.band=Number(button.dataset.band);render();return}
    if(action==='fx-toggle'){state.fx[index].enabled=!state.fx[index].enabled;render();return}
    if(action==='fx-algorithm'){return}
    if(action==='fx-add'){showToast('All eight FX slots are in use');return}
    if(action==='routing-tab'){state.routingTab=button.dataset.tab;render();return}
    if(action==='confirm-routing'){confirmAction('Apply routing changes?','Apply the selected routing assignments? This affects multiple outputs.','routing','Apply routing');return}
    if(action==='scene-select'){state.scene=Number(button.dataset.scene);render();return}
    if(action==='recall-scene'){const scene=Number(button.dataset.scene);confirmAction(`Recall “${sceneNames[scene]}”?`,'Scene recall changes console state. This demo only updates the active scene.','scene:'+scene,'Recall scene');return}
    if(action==='go-next'){confirmAction('Recall next cue?','Recall the next scene in the cue list? This demo changes the active scene only.','next','Go next');return}
    if(action==='save-scene'){showToast('Scene saved (demo)');return}
    if(action==='phantom'){confirmAction('+48 V phantom power','Phantom power can damage unbalanced or line-level equipment. Confirm activation for the selected input.','phantom','Enable +48 V');return}
    if(action==='talkback'){state.talkback=!state.talkback;render();return}
    if(action==='oscillator'){state.oscillator=!state.oscillator;render();return}
    if(action==='record'){state.recording=!state.recording;render();return}
    if(action==='stop-record'){state.recording=false;render();return}
    if(action==='sim-connect'){showToast('DEMO mode: no OSC packets sent');return}
    if(action==='channel-next'){state.channel=(state.channel+1)%channels.length;render();return}
    if(action==='switch'){button.classList.toggle('on');button.textContent=button.classList.contains('on')?'ON':'OFF';return}
    if(action==='polarity'){button.classList.toggle('selected');return}
    if(action==='toast'){showToast(button.dataset.message||'Demo control');return}
  })

  document.addEventListener('input',event=>{
    const input=event.target
    if(input.matches('[data-level-index]')){
      const index=Number(input.dataset.levelIndex),value=Number(input.value),percent=Math.max(4,Math.min(96,((value+60)/66)*100))
      if(input.dataset.levelType==='master'){state.master=value;const output=$('.master-readout output');if(output)output.innerHTML=`${formatDb(value)} <small>dB</small>`}
      else {channels[index].level=value;const tile=input.closest('.channel-tile');if(tile){$('.fader-readout output',tile).textContent=formatDb(value);$('.fader-fill',tile).style.height=`${percent}%`;$('.fader-cap',tile).style.bottom=`${percent}%`}}
    }
    if(input.matches('[data-pan-index]'))channels[Number(input.dataset.panIndex)].pan=Number(input.value)
    if(input.matches('[data-fx-mix]')){const index=Number(input.dataset.index);state.fx[index].mix=Number(input.value);input.parentElement.querySelector('output').textContent=`${input.value}%`}
    if(input.matches('[data-action="eq-slider"]')){const output=input.parentElement.querySelector('strong');if(output)output.textContent=input.value}
  })

  document.addEventListener('change',event=>{
    const input=event.target
    if(input.matches('[data-action="sof-check"]')){state.sendMode=input.checked;render();return}
    if(input.matches('[data-action="target"]')){state.target=Number(input.value);render();return}
    if(input.matches('#densitySelect,#densityMain')){state.density=input.value;render();return}
    if(input.matches('#statusSelect')){setStatus(input.value);if(state.view==='Setup')render();return}
    if(input.matches('[data-action="fx-algorithm"]')){state.fx[Number(input.dataset.index)].name=input.value;return}
    if(input.matches('[data-route-index]')){state.routingSource[Number(input.dataset.routeIndex)]=input.value;return}
  })

  document.addEventListener('dblclick',event=>{
    const input=event.target.closest('[data-level-index]')
    if(!input)return
    input.value='0';input.dispatchEvent(new Event('input',{bubbles:true}))
  })

  $('#confirmDialog').addEventListener('close',()=>{
    if($('#confirmDialog').returnValue!=='confirm')return
    const action=state.confirm
    if(action==='phantom'){state.phantom=!state.phantom;render();showToast(`+48 V ${state.phantom?'enabled':'disabled'} (demo)`)}
    else if(action==='next'){state.scene=(state.scene+1)%sceneNames.length;render()}
    else if(action&&action.startsWith('scene:')){state.scene=Number(action.split(':')[1]);render()}
    else if(action==='routing'){showToast('Routing changes applied (demo)')}
    state.confirm=null
  })

  document.addEventListener('click',event=>{
    if(!event.target.closest('.overflow-menu')&&!event.target.closest('[data-action="toggle-menu"]'))$('#overflowMenu').hidden=true
  })

  $('#clock').textContent=new Intl.DateTimeFormat('en-GB',{hour:'2-digit',minute:'2-digit'}).format(new Date())
  setStatus(state.status)
  render()
})()
