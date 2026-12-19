// Run against a scratch copy only. No native IPC or real installations.
const fs=require('node:fs'),path=require('node:path'),os=require('node:os');
const {spawnSync}=require('node:child_process');
const {pathToFileURL}=require('node:url');
const browser=process.argv[2];
if(!browser)throw Error('Pass a Chrome or Chromium executable / 请指定 Chrome 或 Chromium 路径');
const dir=fs.mkdtempSync(path.join(os.tmpdir(),'appshelf-test-'));
try{
  for(const x of ['app.js','messages.js','style.css'])fs.copyFileSync('ui/'+x,path.join(dir,x));
  fs.copyFileSync('tests/mock.js',path.join(dir,'mock.js'));
  const file=path.join(dir,'test.html');
  fs.writeFileSync(file,fs.readFileSync('ui/index.html','utf8').replace('<script defer','<script src="mock.js"></script><script defer'));
  for (const [key,width,dark] of [['en-details',880,true],['zh-details',1130,false],['en-offline',880,true],['zh-offline',1130,false],['zh-offline',880,true],['en-offline',1130,false],['en-lifecycle',880,true],['zh-lifecycle',1130,false],['en-pages',880,true],['zh-pages',1130,false],['en-suite',900,true],['zh-suite',900,false],['zh',1130,false],['en-preview',880,true],['en-prefs',880,false],['zh-preview',880,true]]){
    const args=['--headless=new','--disable-gpu','--no-first-run','--disable-background-networking','--disable-extensions','--disable-sync','--user-data-dir='+path.join(dir,key),'--window-size='+width+',590','--virtual-time-budget=2400','--dump-dom'];
    if(dark)args.push('--force-dark-mode');
    const p=spawnSync(browser,[...args,pathToFileURL(file).href+'#'+key],{encoding:'utf8',windowsHide:true,timeout:30000});
    if(p.status!==0||!p.stdout.includes('data-qa="pass"'))throw Error(key+' '+(p.error||p.stdout?.match(/data-qa="[^"]+"/)?.[0]||p.stderr));
    console.log('OK',key);
  }
} finally {
  fs.rmSync(dir,{recursive:true,force:true,maxRetries:3,retryDelay:250});
}
