/* VOLTRIX WebUI. KSU uses its official root JS API; the companion APK exposes a strict native bridge. */
const $ = (id) => document.getElementById(id);
const toast = (message) => { const el=$('toast'); el.textContent=message; el.classList.add('show'); setTimeout(()=>el.classList.remove('show'),2600); };
let current = { profile:'normal', slow_duration_hours:4, charge_limit_percent:0, night_enabled:false, night_target_percent:80, night_finish_by:'07:00', popup_enabled:true };
const popupMode = new URLSearchParams(location.search).get('mode') === 'popup';
if (popupMode) document.body.classList.add('popup-mode');
async function invoke(args) {
  if (window.VoltrixNative && typeof window.VoltrixNative.exec === 'function') {
    const raw = window.VoltrixNative.exec(JSON.stringify(args)); return JSON.parse(raw);
  }
  if (window.VoltrixKsuExec) return await window.VoltrixKsuExec(args);
  throw new Error('Open this page from KernelSU WebUI or the VOLTRIX companion.');
}
async function ctl(...args) { const result=await invoke(args); if(result.exit_code!==0) throw new Error(result.stderr||result.stdout||'Command failed'); return result.stdout||''; }
async function load() {
  try { const raw=await ctl('status','--json'); const s=JSON.parse(raw); current={...current,...s};
    $('version').textContent=s.version||'2.0.1'; $('statusTitle').textContent=s.connected?'Charger connected':'Not charging'; $('statusDetail').textContent=s.charging?'Power supply reports charging':(s.connected?`Connected · ${s.charger_type||'power input'}`:'Waiting for a power event'); $('capacity').textContent=s.capacity_percent??'--';
    $('voltage').textContent=s.voltage_now_uv?`${(s.voltage_now_uv/1e6).toFixed(2)} V`:'--'; $('current').textContent=s.current_now_ua?`${(Math.abs(s.current_now_ua)/1000).toFixed(0)} mA`:'--'; $('state').textContent=s.charging?'Charging':(s.connected?'Connected':'Idle');
    $('slowLabel').textContent=`${s.slow_duration_hours||4} hour session`; $('limit').value=String(s.charge_limit_percent||0); $('night').checked=!!s.night_enabled; $('nightTarget').value=String(s.night_target_percent||80); $('nightFinish').value=s.night_finish_by||'07:00'; $('popup').checked=s.popup_enabled!==false; $('nightOptions').style.display=$('night').checked?'flex':'none';
    document.querySelectorAll('[data-profile]').forEach(b=>b.classList.toggle('active',b.dataset.profile===s.profile)); document.querySelectorAll('[data-hours]').forEach(b=>b.classList.toggle('selected',Number(b.dataset.hours)===(s.slow_duration_hours||4)));
  } catch(e) { $('statusTitle').textContent='VOLTRIX offline'; $('statusDetail').textContent=e.message; }
}
document.querySelectorAll('[data-profile]').forEach(b=>b.addEventListener('click',async()=>{try{await ctl('set-profile',b.dataset.profile);toast(`${b.dataset.profile.toUpperCase()} profile selected`);await load();}catch(e){toast(e.message)}}));
document.querySelectorAll('[data-hours]').forEach(b=>b.addEventListener('click',async()=>{try{await ctl('set-slow-duration',b.dataset.hours);toast(`Slow session: ${b.dataset.hours}h`);await load();}catch(e){toast(e.message)}}));
$('limit').addEventListener('change',async e=>{try{await ctl('set-charge-limit',e.target.value);toast('Charge limit saved');await load();}catch(err){toast(err.message)}});
$('night').addEventListener('change',async e=>{try{await ctl('set-night',e.target.checked?'on':'off');$('nightOptions').style.display=e.target.checked?'flex':'none';toast('Night hold updated');}catch(err){toast(err.message)}});
$('nightTarget').addEventListener('change',async e=>{try{await ctl('set-night-target',e.target.value);toast('Night target saved');}catch(err){toast(err.message)}});
$('nightFinish').addEventListener('change',async e=>{try{await ctl('set-night-finish',e.target.value);toast('Resume time saved');}catch(err){toast(err.message)}});
$('popup').addEventListener('change',async e=>{try{await ctl('set-popup',e.target.checked?'on':'off');toast('Popup setting saved');}catch(err){toast(err.message)}});
$('refresh').addEventListener('click',load);
// Init after the KSU ES module bridge has loaded; native APK bridge is injected before page scripts.
document.addEventListener('DOMContentLoaded',()=>{ load(); });
