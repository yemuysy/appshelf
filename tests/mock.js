window.addEventListener('error',e=>document.body.dataset.err=e.message+' '+e.lineno);const [qaLocale,scene]=location.hash.slice(1).split('-');
localStorage.setItem('lang',qaLocale);
const demo={format:'appshelf/1',packages:['7zip.7zip','Bruno.Bruno','DBeaver.DBeaver.Community','Git.Git','Google.Chrome.EXE','LocalSend.LocalSend','Obsidian.Obsidian','ShareX.ShareX','VSCodium.VSCodium','voidtools.Everything'].map((id,i)=>({id,version:['26.06','4.4.0','26.3.0','2.56.1','144.0.0','1.16.1','1.15.1','22.5.0','1.105','1.4.1'][i]})),manual:['My tool','Portable editor'],preferences:{'Everything.show_mouseover':true,'ShareX.ShowTray':false}};
let requested=0,mark=false;
let attempt=0,exportData=null,writes=0;
let calls=0,reads=0,nextFailure=null;
let pendingScan,releaseScan,releaseInstall,importFailure=false;
window.__TAURI__={core:{invoke:async(cmd,args)=>{
 if(cmd==='local_inventory'){
   reads++;
   if(scene==='offline'&&reads===3)throw 'failed';
   const items=demo.packages.map(({id,version})=>({name:id.split('.')[0],version}));
   items.push({name:'简体中文 Example',version:'2.0'});
   if(scene==='details')return {items,batch:reads,comparison:mark?{name:'Bruno',path:'D:\\soft\\Bruno',outcome:'possibleLeftover'}:null};
   return {items,servicingKnown:true,servicing:['local','offline'].includes(scene)&&reads===1,partial:reads===2,truncated:false};
 }
 if(cmd==='location'){
   if(!args.batch||Object.hasOwn(args,'path')||args.name!=='Bruno')throw 'noLocation';
   mark=args.watch;
   return {path:'D:\\soft\\Bruno',canCompare:true};
 }
 if(cmd==='forget_location'){mark=false;return}
 if(cmd==='installed_apps'){requested++;if(Object.keys(args).length)throw 'failed';throw 'openSettingsError'}
 if(cmd==='scan'){calls++;if(nextFailure)throw nextFailure}
 if(cmd==='release_info')return {version:'0.2.5',repo:'yemuysy/appshelf',windows:true};
 if(cmd==='portable_list')return ['AppShelf','DevPanel','LanBridge','FileSort','BackupManager','DocNest','QuickFind','AutoFlow',...(scene==='suite'?['SnapKit','DiskMap','ApiDesk']:[])].map((name,i)=>({name,path:'D:/Apps/'+name+(name==='DevPanel'?'/Preview/':'/')+name+'.exe',version:['0.2.1','0.3.2','0.3.1','0.5.4','0.3.3','0.2.2','0.2.0','0.1.2'][i]||'0.1.0',rollback:i<7,readOnly:i>=8}))
 if(cmd==='portable_check')return {latest:'0.2.2',newer:true,bytes:123}
 if(cmd==='scan'&&pendingScan){
   pendingScan=args.id;
   return new Promise((resolve,reject)=>{releaseScan=reject});
 }
 if(cmd==='cancel_scan'){
   if(args.id!==pendingScan)throw Error('stale scan');
   releaseScan('scanCancelled');return;
 }
 if(cmd==='scan'&&scene==='lifecycle'){
   const manifest=structuredClone(demo);manifest.packages[0].version='';
   return {manifest,issues:[],multiple:['7zip.7zip']}
 }
 if(cmd==='scan')return {manifest:structuredClone(demo),issues:[]};
 if(cmd==='save'){exportData=args.manifest;return true}
 if(cmd==='load'&&importFailure)throw 'versionConflict';
 if(cmd==='load'&&['lifecycle','closing'].includes(scene))return {...demo,packages:['Acme.Editor','Acme.Notebook','Acme.Reader'].map(id=>({id,version:'1.0'}))};
 if(cmd==='load')return {...demo,packages:[{id:'Git.Git',version:'1'},{id:'Other.App',version:'3.1.2'}],preferences:{'ShareX.ShowTray':true,'Everything.show_mouseover':false}};
 if(cmd==='install'&&['lifecycle','closing'].includes(scene)){
  attempt++;
  return new Promise(resolve=>{releaseInstall=resolve});
 }
 if(cmd==='install'){attempt++;return attempt===1?10:0}
 if(cmd==='preferences'){writes++;return}
 throw Error(cmd)
}}};
addEventListener('load',async()=>{
 const wait=()=>new Promise(r=>setTimeout(r,45));
 const check=(v,k)=>{if(!v)throw Error(k)};
 try{
 await wait();
 check($('rows').children.length===11&&reads===1&&!calls&&onDevice(),'local startup');
 if(scene==='details'){
   $('search').value='Bruno';$('search').dispatchEvent(new Event('input'));
   const detail=$('rows').querySelector('.detailButton');
   detail.click();await wait();
   check($('details').open&&!localPicks.size&&!requested&&!mark&&$('appPath').textContent==='D:\\soft\\Bruno','read location');
   $('checkOnce').click();await wait();check(mark&&!requested&&pendingCheck,'explicit check');
   $('openWindowsApps').click();await wait();
   check(requested===1&&$('locationState').textContent===t('openSettingsError'),'settings error');
   $('closeDetails').click();
   check(!detail.disabled&&$('search').value==='Bruno'&&!$('appPath').textContent,'preserve task');
   $('refreshLocal').click();await wait();
   check(!$('comparison').hidden&&!pendingCheck&&$('compareText').textContent.includes('Bruno')&&!calls,'compare once');
   $('dismissCheck').click();await wait();check($('comparison').hidden&&!$('comparePath').textContent,'dismiss');
   document.body.dataset.qa='pass';return
 }
 if(scene==='local'){document.body.dataset.qa='pass';return}
 if(scene==='offline'){
   check($('notice').textContent===t('sourceServicing')&&!$('notice').hidden,'busy source');
   $('rows').querySelector('input').click();
   $('action').click();await wait();
   check(exportData.manual.length===1&&exportData.packages.length===0&&Object.keys(exportData.preferences).length===0,'reminders only');
   document.dispatchEvent(new KeyboardEvent('keydown',{key:'r',ctrlKey:true}));await wait();
   check(reads===2&&!calls&&$('help').textContent.includes(t('localPartial'))&&localPicks.size===1,'local refresh');
   $('refreshLocal').click();await wait();
   check(reads===3&&!calls&&$('notice').textContent===t('localError')&&$('rows').children.length===11,'failed local refresh');
   for(const failure of ['timeout','sourceServicing','scanFailed','noWinget']){
     nextFailure=failure;$('rescan').click();await wait();
     check($('rows').children.length===11&&localPicks.size===1&&$('empty').hidden,'failed match');
     check($('notice').textContent===t(failure)&&document.body.innerText.split(t(failure)).length===2,'single notice');
   }
   $('import').click();await wait();
   check(!$('rows').querySelector('input')&&$('action').disabled,'unverified restore');
   $('tabs').children[2].click();
   check(!$('rows').querySelector('input')&&$('action').disabled,'unverified preferences');
   nextFailure=null;$('home').click();
 }
 $('rescan').click();await wait();
 check($('rows').children.length===10&&verified&&tab==='packages','scan');
 if(scene==='offline'){
   $('rows').querySelector('input').click();
   nextFailure='timeout';$('rescan').click();await wait();
   check(!verified&&checked.home.size===1&&$('rows').children.length===10&&$('action').disabled,'stale snapshot');
   $('restore').click();check(!$('rows').querySelector('input')&&$('action').disabled&&!attempt&&!writes,'no stale access');
   nextFailure=null;$('rescan').click();await wait();
   check(verified&&$('rows').querySelectorAll('input').length===1&&checked.home.size===1,'recovery');
   $('home').click();check(onDevice()&&localPicks.size===1&&!attempt&&!writes,'local retained');
   check(document.body.scrollWidth<=innerWidth&&document.querySelector('header').scrollWidth<=document.querySelector('header').clientWidth,'layout');
   document.body.dataset.qa='pass';return;
 }
 if(['lifecycle','closing','scanning','conflict'].includes(scene)){
   if(scene==='lifecycle')check($('rows').textContent.includes(t('multipleVersions')),'multiple versions');
   $('rows').querySelector('input').click();pendingScan=true;
   $('rescan').click();await wait();
   check($('action').textContent===t('cancelScan')&&!$('action').disabled,'cancel available');
   if(scene==='scanning'){document.body.dataset.qa='pass';return}
   $('action').click();await wait();
   check(!busy&&notification[0]==='scanCancelled'&&pack().packages.length===1,'cancel preserves selection');
   pendingScan=false;$('rescan').click();await wait();
   check(!busy&&local.packages.length===10&&pack().packages.length===1,'rescan');
   $('import').click();await wait();const last=plan;
   importFailure=true;$('import').click();await wait();
   check(plan===last&&$('notice').textContent.includes(t('versionConflict'))&&$('notice').textContent.includes(t('previousPlan')),'conflict');
   if(scene==='conflict'){document.body.dataset.qa='pass';return}
   $('all').click();$('action').click();$('proceed').click();await wait();
   check(attempt===1&&busy==='batch','busy');
   if(scene==='lifecycle'){
     $('action').click();releaseInstall(0);await wait();
     check(attempt===1&&!busy&&notification[0]==='stopped'&&notification[1].skipped===2&&activeRows().length===2,'stop between items');
     $('action').click();$('proceed').click();await wait();
   }
   window.dispatchEvent(new Event('appshelf-closing'));await wait();
   check(closing&&cancelled&&busy==='batch'&&$('action').disabled&&$('notice').textContent===t('closing'),'pending close');
   check($('status').textContent.includes('Acme.')&&document.body.scrollWidth<=innerWidth,'visible progress');
   if(scene==='closing'){document.body.dataset.qa='pass';return}
   releaseInstall(41);await wait();
   check(!busy&&attempt===2&&notification[0]==='closeResult'&&notification[1].skipped===1&&log[0].code==='0x29','final result');
   document.body.dataset.qa='pass';return
 }
 const settings=$('appSettings'),entry=$('openSettings');
 entry.focus();entry.click();
 check(settings.open&&settings.contains($('lang'))&&settings.contains($('versionButton')),'settings');
 if(scene==='settings'){document.body.dataset.qa='pass';return}
 $('versionButton').click();await wait();
 check($('releaseWindow').open&&$('releaseWindow').textContent.includes('0.2.5'),'update');
 $('releaseWindow').close();await wait();
 $('finishPrefs').click();
 check(!settings.open&&document.activeElement===entry,'focus');
 $('search').value='Git';$('search').oninput();
 $('search').focus();
 document.dispatchEvent(new KeyboardEvent('keydown',{key:',',ctrlKey:true}));
 check(settings.open,'keyboard');
 document.dispatchEvent(new KeyboardEvent('keydown',{key:'o',ctrlKey:true}));
 check(!plan,'modal shortcuts');
 $('lang').value=qaLocale==='zh'?'en':'zh';$('lang').dispatchEvent(new Event('change'));
 check(localStorage.getItem('lang')!==qaLocale,'locale saved');
 $('lang').value=qaLocale;$('lang').dispatchEvent(new Event('change'));
 $('finishPrefs').click();
 check(document.activeElement===$('search')&&$('search').value==='Git'&&$('rows').children.length===1,'return');
 if(scene==='pages'){
   const sample=n=>Array.from({length:n},(_,i)=>({id:'Pkg.'+(1000+i),version:'1.0'}));
   local.packages=sample(235);
   $('search').value='';$('search').oninput();
   check(!$('pager').hidden&&$('rows').children.length===100&&$('prevPage').disabled,'paginate');
   $('all').click();check(pack().packages.length===235,'all filtered pages');
   $('nextPage').click();$('nextPage').click();
   check($('nextPage').disabled&&$('rows').children.length===35,'last page');
   $('rows').querySelector('input').click();
   check(pack().packages.length===234,'individual');
   $('scroll').scrollTop=87;const top=$('scroll').scrollTop;
   entry.click();$('lang').value=qaLocale==='zh'?'en':'zh';$('lang').dispatchEvent(new Event('change'));$('finishPrefs').click();
   check(top>0&&$('scroll').scrollTop===top&&$('rows').children.length===35&&pack().packages.length===234,'page and scroll preserved');
   $('search').value='pkg.12';$('search').oninput();
   check($('pager').hidden&&$('rows').children.length===35,'filter');
   $('all').click();$('all').click();check(pack().packages.length===200,'only filtered');
   document.body.dataset.qa='pass';return;
 }
 $('search').value='Git';$('search').oninput();$('all').click();
 $('tabs').children[2].click();$('all').click();
 $('export').click();await wait();check(exportData.packages.length===1&&exportData.manual.length===2&&Object.keys(exportData.preferences).length===0,'export');
 $('import').click();await wait();check($('rows').querySelectorAll('input').length===1,'skip installed');
 $('all').click();$('action').click();check($('confirm').open,'prompt');$('cancel').click();check(attempt===0,'cancel');
 $('action').click();$('proceed').click();await wait();check(attempt===1&&activeRows().length===1,'retry');
 $('action').click();$('proceed').click();await wait();check(attempt===2&&!activeRows().length,'success');
 $('tabs').children[2].click();$('rows').querySelector('input').click();$('action').click();$('proceed').click();await wait();
 check(writes===1&&$('rows').querySelectorAll('input').length===1,'preference');
 $('history').click();check($('rows').children.length===3,'log');
 $('home').click();$('clear').click();$('rescan').click();await wait();
 $('rows').querySelector('input').click();$('rows').children[3].querySelector('input').click();
 $('portable').click();await wait()
 check($('versions').children.length===(scene==='suite'?11:8)&&!$('versions').textContent.includes('ModelHub')&&$('versions').textContent.includes('QuickFind')&&!$('versions').textContent.includes('ProjectHub'),'portable list')
 check(!$('versions').textContent.includes('CodePinyin'),'not on the list');
 if(scene==='suite'){
   $('versions').scrollTop=$('versions').scrollHeight;
   check($('versions').scrollWidth<=$('versions').clientWidth&&$('suite').scrollHeight<=$('suite').clientHeight+1,'list scrolls independently');
   $('versions').scrollTop=0;
 }
 for(const [offset,name] of ['SnapKit','DiskMap','ApiDesk'].entries()){
   const row=$('versions').children[8+offset];
   if(scene==='suite')check(row.textContent.includes(name)&&row.textContent.includes('0.1.0')&&row.textContent.includes(t('inventoryOnly'))&&!row.querySelector('button'),'read only '+name);
   else check(!row,'no invented entry '+name);
 }
 const first=$('versions').firstElementChild
 first.querySelector('button').click();await wait()
 check(first.textContent.includes('0.2.1 → 0.2.2')&&first.querySelectorAll('button').length===2,'version actions')
 if(scene!=='suite')$('suiteClose').click()
 if(scene==='preview'){ $('import').click();await wait();$('all').click()}
 if(scene==='prefs')$('tabs').children[3].click();
 check(document.querySelector('.toolbar').scrollWidth<=document.querySelector('.toolbar').clientWidth,'overflow');
 document.body.dataset.qa='pass'
 }catch(e){document.body.dataset.qa=String(e)}
});
