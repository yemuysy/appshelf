'use strict';
const $=id=>document.getElementById(id);
const icons={
  settings:'M3 6h18M3 12h18M3 18h18M9 4v4m6 2v4m-9 2v4',
  books:"M3 19h18M6 15V7m5 8V4m8 11-3-8",clock:"M21 12a9 9 0 1 1-18 0 9 9 0 1 1 18 0M12 7v6l3 1",folder:"M2 6h8l2 2h10l-2 11H4zM3 10h18",save:"M12 3v12m-5-5 5 5 5-5M4 15v5h16v-5",restore:"M3 10a9 9 0 1 1 2 8M3 4v6h6M12 8v5l3 1",
  sidebar:'M3 4h18v16H3zM10 4v16M6 8h1m-1 4h1',
  logo:'M4 6l5 6-5 6m8 0h8M17 6h1',terminal:'M4 6l6 6-6 6m9 0h7',
  device:'M3 4h18v13H3zM8 21h8m-4-4v4',plus:'M12 5v14M5 12h14',
  globe:'M22 12a10 10 0 1 1-20 0 10 10 0 1 1 20 0M2 12h20M12 2q-9 10 0 20 9-10 0-20',
  refresh:'M20 11A8 8 0 1 0 18 18M20 5v6h-6',search:'M17 10a7 7 0 1 1-14 0 7 7 0 1 1 14 0m-2 5 6 6',
  ports:'M9 2h6v5H9zM5 17h5v5H5zM15 17h5v5h-5zM12 7v5M7 17v-5h10v5',
  services:'M3 4h18v6H3zM3 14h18v6H3zM7 7h1m-1 10h1',
  docker:'M12 2 2 7.5V17l10 5 10-5V7.5zM2 7.5l10 5 10-5m-10 5V22M7 5l10 5',
  layers:'M12 3 2 8l10 5 10-5zM2 12l10 5 10-5M2 16l10 5 10-5',
  trash:'M3 6h18M9 6V3h6v3m4 0-1 15H6L5 6m5 4v7m4-7v7'
};
function icon(e,name){
  const ns='http://www.w3.org/2000/svg';
  const svg=document.createElementNS(ns,'svg'),path=document.createElementNS(ns,'path');
  svg.setAttribute('viewBox','0 0 24 24');svg.setAttribute('aria-hidden','true');
  path.setAttribute('d',icons[name]);svg.append(path);e.replaceChildren(svg);return e;
}
function el(tag,txt,cls){const n=document.createElement(tag);if(txt!==undefined)n.textContent=txt;if(cls)n.className=cls;return n}
const invoke=(cmd,args={})=>window.__TAURI__.core.invoke(cmd,args);
const tabs=['packages','manual','preferences'];
const lang=()=>pref==='zh'||(pref==='auto'&&navigator.language.toLowerCase().startsWith('zh'));
const t=(key,args={})=>(messages[key]?.[lang()?0:1]||key).replace(/\{(\w+)\}/g,(_,k)=>String(args[k]??''));
const now=()=>new Date().toTimeString().slice(0,8);
const errorKey=e=>Object.hasOwn(messages,String(e))?String(e):'failed';
const checked={home:new Set(),restore:new Set(),history:new Set()};
const blank=()=>({format:'appshelf/1',packages:[],manual:[],preferences:{}});
function savedLanguage(){
 try{
  const saved=localStorage.getItem('lang');
  if(['zh','en','auto'].includes(saved))return saved;
 }catch{ /* Follow the system if storage is unavailable. */ }
 return 'auto';
}
const PAGE_SIZE=100, LOG_LIMIT=1000;
let pageIndex=0,trimmed=false;
let pref=savedLanguage(),page='home',tab='inventory',local=null,plan=null,stamp='',issues=[];
let busy='',notification=null,progress={},cancelled=false,sort=0,dir=1;
let multiple=new Set(),scanId=Date.now(),scanStopping=false,closing=false;
const log=[];
let inventory=null,inventoryStamp='',verified=false;
const onDevice=()=>page==='home'&&tab==='inventory';
const availableTabs=()=>page==='home'?(local?['inventory',...tabs]:['inventory']):tabs;
const localPicks=new Set();
const selected=()=>onDevice()?localPicks:checked[page];
const canExport=()=>onDevice()?!!localPicks.size:verified&&!!checked.home.size;
const rowId=item=>JSON.stringify([item.name,item.version]);
const reminder=item=>item.version?item.name+' ('+item.version+')':item.name;
const encoder=new TextEncoder();
const actionKey=()=>page==='home'?'export':!plan?'import':tab==='preferences'?'apply':'install';
function alertText(key,args={}){notification=key?[key,args]:null}
function rowsOf(section=tab){
  if(page==='history')return log.map(r=>({cols:[r.time,r.id,t(r.key)+(r.code?' · '+r.code:'')],color:r.key==='success'?'good':'bad'}));
  if(page==='home'&&section==='inventory')return (inventory?.items||[]).map(item=>{
    const ok=encoder.encode(reminder(item)).length<=500;
    return {item,id:rowId(item),label:reminder(item),ok,cols:[item.name,item.version||'—',t(ok?'note':'reminderOnly')]};
  });
  const restoring=page==='restore',data=restoring?plan:local;
  if(!data)return [];
  const base=local||blank();
  const present=restoring&&section==='packages'?new Map(base.packages.map(p=>[p.id.toLowerCase(),p])):null;
  if(section==='packages')return data.packages.map(p=>{
    const key=p.id.toLowerCase(),here=present?.get(key);
    const installedVersion=multiple.has(key)?t('multipleVersions'):(restoring?here:p)?.version||'—';
    const state=!verified?'unverified':!here?'missing':here.version&&p.version&&here.version!==p.version?'different':'installed';
    return {id:'p:'+p.id,label:p.id,ok:verified&&(!restoring||!here),
      cols:restoring?[p.id,p.version||'—',installedVersion,t(state)]:[p.id,installedVersion,t('installed')],
      color:!verified?'':!restoring||state==='installed'?'good':state==='missing'?'bad':''};
  });
  if(section==='manual')return data.manual.map((s,i)=>({id:'m:'+i,label:s,ok:!restoring&&verified,cols:[s,t('note')]}));
  const yes=b=>b===undefined?'—':t(b?'on':'off');
  return Object.entries(data.preferences).map(([k,v])=>{
    const [app,name]=k.split('.'),here=base.preferences[k];
    const state=!verified?'unverified':here===undefined?'firstRun':v===here?'same':'change';
    return {id:'s:'+k,label:app+' · '+t(name),ok:verified&&(!restoring||state==='change'),
      cols:restoring?[app,t(name),yes(v),yes(here),t(state)]:[app,t(name),yes(v)],color:state==='change'?'bad':''};
  });
}
function activeRows(){return rowsOf().filter(r=>r.ok&&selected().has(r.id))}
function pack(){
  const m=blank(),s=checked.home;
  if(onDevice()){
    m.manual=(inventory?.items||[]).filter(x=>localPicks.has(rowId(x))).map(reminder);
    return m;
  }
  m.packages=local.packages.filter(x=>s.has('p:'+x.id));
  m.manual=local.manual.filter((_,i)=>s.has('m:'+i));
  m.preferences=Object.fromEntries(Object.entries(local.preferences).filter(([k])=>s.has('s:'+k)));
  return m;
}
function language(){
  document.documentElement.lang=lang()?'zh-CN':'en';
  document.querySelectorAll('[data-t]').forEach(e=>e.textContent=t(e.dataset.t));
  $('lang').value=pref;$('search').placeholder=t('search');$('search').setAttribute('aria-label',t('search'));
  $('collapse').title=t($('sidebar').hidden?'show':'hide');$('collapse').setAttribute('aria-label',$('collapse').title);
}
function navigate(next,section=next==='home'?'inventory':'packages'){
  page=next;tab=section;pageIndex=0;sort=0;dir=1;$('search').value='';render();
}
function render(){
  language();showComparison();
  const home=page==='home',hist=page==='history',loaded=home?(onDevice()?inventory:local):plan;
  for(const k of ['home','restore','history']){
    $(k).classList.toggle('selected',k===page);$(k).setAttribute('aria-pressed',String(k===page));
  }
  $('section').textContent=t(home?'pick':page);$('title').textContent=t(page);
  const scanning=busy==='scan';
  $('refreshLocal').hidden=!onDevice()||scanning;
  $('refreshLocal').disabled=!!busy||closing;
  $('rescan').disabled=!!busy||closing;$('rescan').hidden=hist||scanning;
  for(const id of ['portable','openSettings'])$(id).disabled=closing;
  $('export').disabled=!!busy||!canExport();$('import').disabled=!!busy||closing;
  $('action').hidden=!scanning&&busy!=='batch'&&(hist||!home&&!!plan&&tab==='manual');
  const info=scanning?(scanStopping?'cancelling':'busy'):busy==='batch'?'running':busy==='inventory'?'readingLocal':
    hist?'activityHint':home?(onDevice()?inventory?'localReady':'pick':verified?'updated':'outdated'):plan?'loaded':'openFirst';
  $('status').textContent=t(info,busy==='batch'?progress:{time:onDevice()?inventoryStamp:stamp,n:inventory?.items.length||0});
  $('status').className=busy?'':info==='outdated'?'err':loaded?'ok':'';
  $('notice').hidden=!notification&&(!issues.length||onDevice()||hist);
  $('notice').textContent=notification?t(notification[0],notification[1]):issues.length?t('prefsRead')+' · '+issues.join(', '):'';
  if(notification?.[2])$('notice').append(' '+t(notification[2]));
  const informational=['exported','done','scanCancelled','stopped','closeResult','closingScan','closing'];
  $('notice').className=informational.includes(notification?.[0])&&!notification[1]?.fail?'info':'';
  const sections=availableTabs();
  $('tabs').replaceChildren();$('tabs').hidden=hist||!loaded||sections.length===1;
  if(!$('tabs').hidden)for(const k of sections){
    const b=el('button',t(k),tab===k?'active':'');
    const data=home?local:plan;
    const count=k==='inventory'?inventory?.items.length||0:k==='preferences'?Object.keys(data.preferences).length:data[k].length;
    b.setAttribute('aria-pressed',String(tab===k));b.append(el('small',count));
    b.onclick=()=>{navigate(page,k);$('tabs').querySelector('.active')?.focus()};$('tabs').append(b);
  }
  $('help').hidden=hist||!loaded;
  if(onDevice()){
    $('help').textContent=t('localHint');
    if(inventory?.partial||inventory?.truncated)$('help').append(' '+t('localPartial'));
  }else{
    $('help').textContent=t(!home&&!verified&&tab!=='manual'?'verifyFirst':tab==='packages'?home?'appsHint':'restoreHint':tab==='manual'?home?'manualHint':'manualRestore':home?'prefsHint':'prefsRestore');
  }
  table();
}
function box(what,flag,callback){
  const n=document.createElement('input');n.type='checkbox';n.checked=flag;n.setAttribute('aria-label',what);n.disabled=!!busy;n.onchange=()=>callback(n.checked);return n;
}
function table(){
  const hist=page==='history',home=page==='home',has=hist||!!(home?(onDevice()?inventory:local):plan);
  const titles=hist?['time','item','result']:tab==='manual'?['app','result']:tab==='packages'||onDevice()?
   home?['app','version','result']:['app','requested','version','result']:
   home?['app','setting','current']:['app','setting','desired','current','result'];
  const q=$('search').value.trim().toLowerCase();
  const rows=rowsOf().filter(r=>r.cols.some(x=>x.toLowerCase().includes(q)));
  const cmp=new Intl.Collator(lang()?'zh':'en',{numeric:true,sensitivity:'base'});
  if(!hist)rows.sort((a,b)=>dir*cmp.compare(a.cols[sort],b.cols[sort]));
  const eligible=rows.filter(r=>r.ok),s=selected();
  const canPick=!hist&&(home||tab!=='manual');
  const pages=Math.max(1,Math.ceil(rows.length/PAGE_SIZE));
  pageIndex=Math.min(pageIndex,pages-1);
  $('pager').hidden=pages===1;
  $('pageStatus').textContent=t('pageStatus',{page:pageIndex+1,pages});
  $('prevPage').disabled=!pageIndex;
  $('nextPage').disabled=pageIndex>=pages-1;
  const tr=$('cols');tr.replaceChildren();
  $('scroll').scrollTop=0;
  const list=tr.closest('table');list.hidden=!has||!rows.length;
  list.className=hist?'logs':tab+' '+page;
  if(canPick){
    const th=el('th',undefined,'check');
    const x=box(t('select'),false,flag=>{
      for(const r of eligible)if(flag)s.add(r.id);else s.delete(r.id);
      table();$('all')?.focus();
    });
    x.id='all';x.title=t('select');x.disabled=!!busy||!eligible.length;th.append(x);tr.append(th)
  }
  titles.forEach((k,i)=>{
    const th=el('th');
    if(hist)th.textContent=t(k);else{
      if(i===sort)th.setAttribute('aria-sort',dir===1?'ascending':'descending');
      const b=el('button',t(k)+(i===sort?dir===1?' ↑':' ↓':''));
      b.onclick=()=>{dir=i===sort?-dir:1;sort=i;pageIndex=0;table();$('cols').children[i+Number(canPick)].firstChild.focus()};
      th.append(b)
    }
    tr.append(th)
  });
  if(onDevice())tr.append(el('th',t('details')));
  function sync(){
    const pick=home?s.size:activeRows().length;
    if($('all')){
      const n=eligible.filter(r=>s.has(r.id)).length;
      $('all').indeterminate=n>0&&n<eligible.length;$('all').checked=!!n&&n===eligible.length;
    }
    $('export').disabled=!!busy||closing||!canExport();
    $('action').disabled=closing||(busy==='scan'?scanStopping:busy==='batch'?cancelled:!!busy||actionKey()!=='import'&&(!pick||!(onDevice()||verified)));
    $('action').textContent=busy==='scan'?t(scanStopping?'cancelling':'cancelScan'):busy==='batch'?t(cancelled?'stopping':'stop'):t(actionKey())+(pick?' ('+pick+')':'');
    $('counts').textContent=t('visible',{n:rows.length})+(canPick?'   ·   '+t('selected',{n:pick}):'');
    if(canPick&&pages>1)$('counts').append(el('span',t('allPages'),'pageHint'));
    if(hist&&trimmed)$('counts').append(el('span',t('recentLimit',{n:LOG_LIMIT}),'pageHint'));
    $('clear').hidden=!canPick||!pick||!!busy;$('clear').textContent=t('clear');
  }
  const frag=document.createDocumentFragment();
  for(const row of rows.slice(pageIndex*PAGE_SIZE,(pageIndex+1)*PAGE_SIZE)){
    const line=el('tr');
    if(canPick){
      const td=el('td',undefined,'check');
      if(row.ok){
        line.classList.toggle('chosen',s.has(row.id));
        const toggle=box(row.label,s.has(row.id),v=>{if(v)s.add(row.id);else s.delete(row.id);line.classList.toggle('chosen',v);sync()});
        td.append(toggle);
        line.onclick=e=>{if(e.target!==toggle&&!window.getSelection()?.toString())toggle.click()};
      }
      line.append(td)
    }
    row.cols.forEach((v,i)=>{
      const cell=el('td',v,i===row.cols.length-1?row.color:'');cell.title=v;
      if(i===0&&(tab==='packages'||onDevice())&&!hist){
        const tile=el('b',v.slice(0,1).toUpperCase(),'tile c'+(v.charCodeAt(0)%5));
        tile.setAttribute('aria-hidden','true');cell.prepend(tile);
      }line.append(cell);
    });
    if(row.item){
      const cell=el('td'),b=el('button',t('details'),'detailButton');
      b.setAttribute('aria-haspopup','dialog');b.setAttribute('aria-label',t('appDetails')+' · '+row.label);
      b.disabled=!!busy||closing;
      b.onclick=e=>{e.stopPropagation();void showDetails(row.item)};
      cell.append(b);line.append(cell);
    }
    frag.append(line)
  }
  $('rows').replaceChildren(frag);sync();
  $('empty').hidden=!!rows.length;
  $('empty').querySelector('h2').textContent=t(q?'nomatch':hist?'empty':!home&&!plan?'openFirst':busy==='inventory'?'readingLocal':'empty');
  $('empty').querySelector('p').textContent=!home&&!hist&&!plan?t('openHint'):'';
}
async function cancelScan(){
  if(busy!=='scan'||scanStopping||closing)return;
  const id=scanId;
  scanStopping=true;render();
  try{await invoke('cancel_scan',{id})}
  catch(e){if(busy==='scan'&&id===scanId){scanStopping=false;alertText(errorKey(e));render()}}
}
let compareNotice=null,detailItem=null,detailEpoch=0,pendingCheck=false;
function showComparison(){
 const box=$('comparison'),line=$('compareText'),path=$('comparePath');
 box.hidden=!onDevice()||!compareNotice;
 line.textContent=compareNotice?t(compareNotice.outcome,{name:compareNotice.name}):'';
 path.textContent=compareNotice?.path||'';path.hidden=!path.textContent;
 $('dismissCheck').textContent=t(pendingCheck?'dismissCheck':'dismissResult');
 $('dismissCheck').disabled=!!busy||closing;
}
$('dismissCheck').onclick=async()=>{
 if(busy||closing)return;
 try{
   if(pendingCheck)await invoke('forget_location');
   pendingCheck=false;compareNotice=null;showComparison();$('refreshLocal').focus();
 }catch{alertText('failed');render()}
};
async function showDetails(item){
 if(!onDevice()||busy||closing||$('details').open)return;
 const token=++detailEpoch;
 detailItem={batch:inventory.batch,name:item.name,version:item.version};
 $('appName').textContent=reminder(item);
 $('appPath').textContent='';$('compareInfo').textContent='';
 $('locationState').textContent=t('locationBusy');
 $('copyPath').hidden=$('checkOnce').hidden=$('appPath').hidden=true;
 $('details').showModal();
 try{
  const {path,canCompare}=await invoke('location',{...detailItem,watch:false});
  if(token!==detailEpoch||!$('details').open)return;
  $('locationState').textContent='';$('appPath').textContent=path;
  $('appPath').hidden=$('copyPath').hidden=false;
  $('checkOnce').hidden=!canCompare||pendingCheck;
  $('compareInfo').textContent=t($('checkOnce').hidden?'cannotCompare':'checkInfo');
 }catch(e){if(token===detailEpoch)$('locationState').textContent=t(errorKey(e))}
}
$('copyPath').onclick=async()=>{
 const token=detailEpoch;
 try{
   await navigator.clipboard.writeText($('appPath').textContent);
   if(token===detailEpoch)$('locationState').textContent=t('copiedPath');
 }catch{if(token===detailEpoch)$('locationState').textContent=t('copyDenied')}
};
$('checkOnce').onclick=async()=>{
 if(!detailItem||pendingCheck||$('checkOnce').disabled)return;
 const token=detailEpoch,item=detailItem;
 $('checkOnce').disabled=$('closeDetails').disabled=true;
 try{
   await invoke('location',{...item,watch:true});
   pendingCheck=true;compareNotice={name:item.name,outcome:'pendingCheck'};showComparison();
   if(token===detailEpoch){
     $('checkOnce').hidden=true;$('compareInfo').textContent=t('pendingCheck',{name:item.name});
     $('openWindowsApps').focus();
   }
 }catch(e){if(token===detailEpoch)$('locationState').textContent=t(errorKey(e))}
 finally{$('checkOnce').disabled=$('closeDetails').disabled=false}
};
$('openWindowsApps').onclick=async()=>{
 const token=detailEpoch;
 $('openWindowsApps').disabled=true;
 try{await invoke('installed_apps')}
 catch{if(token===detailEpoch)$('locationState').textContent=t('openSettingsError')}
 finally{$('openWindowsApps').disabled=false}
};
function clearDetails(){
 if(!detailItem)return;
 ++detailEpoch;detailItem=null;
 for(const id of ['appName','appPath','compareInfo','locationState'])$(id).textContent='';
}
$('closeDetails').onclick=()=>{clearDetails();$('details').close()};
$('details').oncancel=e=>{if($('checkOnce').disabled)e.preventDefault();else clearDetails()};
$('details').onclose=()=>{if(!$('details').open)clearDetails()};
async function refreshInventory(){
  if(busy||closing)return;
  busy='inventory';alertText();render();
  try{
    const fresh=await invoke('local_inventory');
    const present=new Set(fresh.items.map(rowId));
    for(const key of localPicks)if(!present.has(key))localPicks.delete(key);
    const {comparison,...snapshot}=fresh;
    inventory=snapshot;inventoryStamp=now();
    pendingCheck=false;compareNotice=comparison||null;
    if(fresh.servicing)alertText('sourceServicing');
  }catch{if(!pendingCheck)compareNotice=null;alertText('localError')}
  finally{busy='';render()}
}
async function scan(){
  if(busy||closing)return;
  busy='scan';verified=false;checked.restore.clear();scanStopping=false;alertText();render();
  try{
    const info=await invoke('scan',{id:++scanId});
    const reminders=new Set((local?.manual||[]).filter((_,i)=>checked.home.has('m:'+i)));
    local=info.manifest;multiple=new Set(info.multiple||[]);issues=info.issues;stamp=now();
    const allowed=new Set([...local.packages.map(x=>'p:'+x.id),...Object.keys(local.preferences).map(k=>'s:'+k)]);

    checked.home=new Set([...checked.home].filter(k=>allowed.has(k)));
    local.manual.forEach((name,i)=>{if(reminders.has(name))checked.home.add('m:'+i)});
    verified=true;
    if(onDevice())navigate('home','packages');
  }catch(e){
    issues=[];
    alertText(errorKey(e))
  }finally{
    busy='';render();
    if(scanStopping&&!closing&&document.activeElement===document.body&&!$('rescan').hidden)$('rescan').focus();
    scanStopping=false;
  }
}
async function file(mode){
  if(busy||closing)return;
  busy=mode;alertText();render();
  try{
    if(mode==='load'){
      const m=await invoke('load');
      if(m){plan=m;checked.restore.clear();navigate('restore',m.packages.length?'packages':m.manual.length?'manual':'preferences')}
    }else if(await invoke('save',{manifest:pack()})){alertText('exported')}
  }catch(e){notification=[errorKey(e),{},mode==='load'&&plan?'previousPlan':null]}
  finally{busy='';render()}
}
function review(){
  const jobs=activeRows();
  if(!verified||!jobs.length||busy)return;
  const apps=tab==='packages';
  $('prompt').textContent=t(apps?'installTitle':'applyTitle',{n:jobs.length});
  $('warning').textContent=t(apps?'confirmInstall':'confirmApply');
  $('review').replaceChildren(...jobs.map(r=>el('li',apps?r.label:r.label+'  ·  '+r.cols[3]+' → '+r.cols[2])));
  $('proceed').textContent=t(apps?'install':'apply');
  $('proceed').onclick=()=>{$('confirm').close();void batch(jobs,apps)};
  $('confirm').showModal();$('cancel').focus()
}
async function batch(jobs,apps){
  if(!verified||busy)return;
  busy='batch';cancelled=false;alertText();
  let ok=0,fail=0;
  const ids=apps?jobs.map(j=>j.label):[...new Set(jobs.map(j=>j.cols[0]))];
  for(const [i,id] of ids.entries()){
    if(cancelled)break;
    progress={i:i+1,total:ids.length,id};render();
    let result='success',code='';
    const group=jobs.filter(j=>(apps?j.label:j.cols[0])===id);
    try{
      if(apps){
        const rc=await invoke('install',{id});
        if(rc!==0){code='0x'+(rc>>>0).toString(16).toUpperCase();throw 'installFailed'}
        local.packages.push({id,version:''});
      }else{
        const updates=Object.fromEntries(group.map(r=>[r.id.slice(2),plan.preferences[r.id.slice(2)]]));
        await invoke('preferences',{app:id,updates});Object.assign(local.preferences,updates);
      }
      for(const row of group)checked.restore.delete(row.id);ok+=group.length;
    }catch(e){
      if(e==='closing'){closing=cancelled=true;break}
      result=errorKey(e);fail+=group.length
    }
    log.unshift({id,time:now(),key:result,code});
    if(log.length>LOG_LIMIT){log.length=LOG_LIMIT;trimmed=true;}
  }
  busy='';alertText(closing?'closeResult':cancelled?'stopped':'done',{ok,fail,skipped:jobs.length-ok-fail});render();
}
window.addEventListener('appshelf-closing',()=>{
  closing=cancelled=true;
  for(const dialog of document.querySelectorAll('dialog[open]'))dialog.close();
  if(busy==='scan')scanStopping=true;
  alertText(busy==='scan'?'closingScan':'closing');render()
});
window.addEventListener('appshelf-close-failed',()=>{
  closing=false;alertText('closeFailed');render()
});
$('refreshLocal').onclick=refreshInventory;
$('rescan').onclick=scan;
$('export').onclick=()=>file('save');$('import').onclick=()=>file('load');
$('action').onclick=()=>{if(busy==='scan'){void cancelScan();return}if(busy==='batch'){cancelled=true;render();return}if(!busy){const k=actionKey();if(k==='export'||k==='import')$(k).click();else review()}};
$('cancel').onclick=()=>$('confirm').close();
$('clear').onclick=()=>{if(page==='home')selected().clear();else for(const r of activeRows())selected().delete(r.id);table()};
for(const view of ['home','restore','history'])$(view).onclick=()=>navigate(view);
$('search').oninput=()=>{pageIndex=0;table()};
for(const [id,delta] of [['prevPage',-1],['nextPage',1]]){
 $(id).onclick=()=>{
  pageIndex=Math.max(0,pageIndex+delta);table();
  const target=$(id).disabled?$(delta<0?'nextPage':'prevPage'):$(id);
  target.focus({preventScroll:true});
 };
}
$('collapse').onclick=()=>{$('sidebar').hidden=!$('sidebar').hidden;$('collapse').setAttribute('aria-expanded',String(!$('sidebar').hidden));language()};
$('openSettings').onclick=()=>{
 if(document.querySelector('dialog[open]'))return;
 $('prefAlert').textContent='';
 $('appSettings').showModal();
};
$('lang').onchange=e=>{
 const next=e.target.value;
 try{localStorage.setItem('lang',next)}
 catch{
  e.target.value=pref;
  $('prefAlert').textContent=t('saveError');
  return;
 }
 const offset=$('scroll').scrollTop;
 $('prefAlert').textContent='';
 pref=next;render();$('scroll').scrollTop=offset;
};
document.addEventListener('keydown',e=>{
 if(e.isComposing||document.querySelector('dialog[open]')||!(e.ctrlKey||e.metaKey)||e.altKey)return;
 if(e.ctrlKey&&e.key===','&&!e.shiftKey){e.preventDefault();$('openSettings').click();return}
 const k=e.key.toLowerCase();
 if(!['f','r','o','s','b','1','2','3','4'].includes(k))return;
 e.preventDefault();
 if(k==='f'){$('search').focus();$('search').select()}
 else if(k==='r'){if(onDevice())void refreshInventory();else if(page!=='history')void scan()}
 else if(k==='b')$('collapse').click();
 else if(k==='o')$('import').click();
 else if(k==='s')$('export').click();
 else if(!$('tabs').hidden&&availableTabs()[Number(k)-1])navigate(page,availableTabs()[Number(k)-1]);
});
document.querySelectorAll('[data-icon]').forEach(e=>icon(e,e.dataset.icon));
refreshInventory();

$('portable').onclick=()=>{$('suite').showModal();scanSuite()}
$('suiteClose').onclick=()=>$('suite').close()
$('scanSuite').onclick=scanSuite
async function scanSuite(){
 const note=$('suiteNote'),list=$('versions')
 note.textContent=t('suiteBusy');list.replaceChildren();$('scanSuite').disabled=true
 try{
 const apps=await invoke('portable_list')
 note.textContent=apps.length?'':t('suiteNone')
 for(const {name,path,version,rollback,readOnly} of apps){
 const line=el('div'),title=el('div'),build=el('span',version||'—','build')
 title.append(el('b',name),el('small',path))
 if(apps.filter(a=>a.name===name).length>1)title.append(el('small',t('suiteMultiple')))
 if(readOnly){line.append(title,build,el('span',t('inventoryOnly'),'badge'));list.append(line);continue}
 const check=el('button',t('suiteCheck'),'plain')
 line.append(title,build,check)
 const manage=async(restore,latest='')=>{
 if(!confirm(t('suiteConfirm')+'\n'+path))return
 try{await invoke('portable_task',{path,version,rollback:restore,latest,zh:lang()});note.textContent=t('suiteStarted')}
 catch{note.textContent=t('suiteError')}
 }
 check.onclick=async()=>{
 check.disabled=true;note.textContent=t('suiteBusy')
 try{
 const info=await invoke('portable_check',{path,version})
 build.textContent=version+' → '+info.latest
 if(info.newer&&info.bytes){check.textContent=t('suiteUpdate');check.onclick=()=>manage(false,info.latest);note.textContent=''}
 else note.textContent=info.newer?t('suiteError'):version===info.latest?t('suiteCurrent'):t('suiteAhead')
 }catch{note.textContent=t('suiteError')}
 finally{check.disabled=false}
 }
 if(rollback){const back=el('button',t('suiteRestore'),'plain');back.onclick=()=>manage(true);line.append(back)}
 list.append(line)
 }
 }catch{note.textContent=t('suiteError')}
 finally{$('scanSuite').disabled=false}
}

;(()=>{
 if(!window.__TAURI__?.core?.invoke)return;
 const messages={
 label:['版本与更新','Version & updates'],current:['当前版本','Current version'],latest:['最新稳定版','Latest stable release'],check:['检查更新','Check for updates'],open:['下载并校验','Download & verify'],rollback:['回退上版','Restore previous'],close:['关闭','Close'],checking:['正在访问 GitHub…','Contacting GitHub…'],error:['无法检查或启动更新，请检查网络或访问发布页。','Unable to check or start the update. Check your connection or visit Releases.'],none:['已是最新版本','Up to date'],manual:['仅在点击检查时连接 GitHub。可复制下方地址查看完整安装包。','Only contacts GitHub on request. Copy the URL below for full packages.'],tip:['Windows 便携版只更换主程序，请先完成正在进行的任务。在新窗口中核对路径，退出本程序后输入 YES 确认。其他依赖变化请下载完整包。','The Windows portable updater replaces only the executable. Finish active tasks, check the path in the new window, quit the app and type YES. Use the full package for dependency changes.'],confirm:['继续打开版本管理窗口？','Open the version manager?'],started:['请在版本管理窗口继续。','Continue in the version manager window.']};
 const zh=()=>document.documentElement.lang.startsWith('zh');
 const vt=k=>messages[k][zh()?0:1];
 const make=(tag,txt)=>{let e=document.createElement(tag);e.textContent=txt||'';return e};
 const btn=(key,f)=>{let e=make('button',vt(key));e.type='button';e.onclick=f;return e};
 const invoke=window.__TAURI__.core.invoke;
 const entry=btn('label',open);
 entry.id='versionButton';entry.setAttribute('aria-haspopup','dialog');
 const foot=document.getElementById('prefLinks');
 if(!foot)return;
 foot.append(entry);
 new MutationObserver(()=>entry.textContent=vt('label')).observe(document.documentElement,{attributes:true,attributeFilter:['lang']});
 async function open(){
 const dlg=make('dialog');dlg.id='releaseWindow';dlg.setAttribute('aria-label',vt('label'));
 const text=make('p',vt('manual')),result=make('p'),actions=make('div'),close=btn('close',()=>dlg.close());
 result.setAttribute('role','status');dlg.append(make('h2',vt('label')),text,result,actions,close);document.body.append(dlg);dlg.onclose=()=>dlg.remove();dlg.showModal();
 try{
 const meta=await invoke('release_info',{check:false});
 const url=make('code','https://github.com/'+meta.repo+'/releases');
 text.before(make('p',vt('current')+'  '+meta.version));text.after(url);
 async function run(rollback,version){
 if(!confirm(vt('confirm')+'\n'+vt('tip')))return;
 try{await invoke('release_task',{rollback,zh:zh(),version});result.textContent=vt('started');actions.replaceChildren()}catch{result.textContent=vt('error')}
 }
 const check=btn('check',async()=>{
 result.textContent=vt('checking');check.disabled=true;
 try{
 let v=await invoke('release_info',{check:true});
 result.textContent=(v.newer?vt('latest'):vt('none'))+'  '+v.latest+(meta.windows&&v.bytes?' · '+(v.bytes/1048576).toFixed(1)+' MiB':'')+'\n'+v.notes;
 if(v.newer&&meta.windows&&v.bytes){actions.prepend(btn('open',()=>run(false,v.latest)));check.remove()}
 }catch{result.textContent=vt('error')}finally{check.disabled=false}
 });
 actions.append(check);
 if(meta.windows){result.before(make('p',vt('tip')));actions.append(btn('rollback',()=>run(true,'')))}
 }catch{result.textContent=vt('error')}
 }
})();
