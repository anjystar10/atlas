// hidden Electron window, temporary profile, no focus, no sound
const {app,BrowserWindow}=require('electron'),fs=require('fs'),path=require('path');
const job=JSON.parse(fs.readFileSync(process.argv[process.argv.length-1],'utf8'));
app.setPath('userData',path.join(__dirname,'profile'));app.commandLine.appendSwitch('mute-audio');app.commandLine.appendSwitch('disable-features','CalculateNativeWinOcclusion');app.commandLine.appendSwitch('disable-renderer-backgrounding');
for(const s of job.switches||[])app.commandLine.appendSwitch(...s);
app.whenReady().then(async()=>{const w=new BrowserWindow({show:false,frame:false,skipTaskbar:true,focusable:false,width:job.w||1536,height:job.h||864,useContentSize:true,x:-6000,y:200,webPreferences:{backgroundThrottling:!!job.throttle}});
 w.setPosition(-6000,200);w.showInactive();w.setPosition(-6000,200);
 const log=[];w.webContents.on('console-message',(e,l,m)=>log.push(e&&e.message||m));
 await w.loadFile(path.resolve(__dirname,job.page||'../index.html'),{query:{test:'1',focus:'1',...(job.query||{})}});w.setPosition(-6000,200);const wait=ms=>new Promise(r=>setTimeout(r,ms)),out=[];
 for(const s of job.steps){try{if(s.hide)w.hide();if(s.size)w.setContentSize(...s.size);if(s.input)for(const e of s.input){w.webContents.sendInputEvent(e);await wait(60)}if(s.js){const r=await w.webContents.executeJavaScript(s.js);if(s.say)out.push([s.say,r])}
  if(s.cpu){const cpu=()=>Object.fromEntries(app.getAppMetrics().map(x=>[x.type+(x.name||''),x.cpu.cumulativeCPUUsage]));await w.webContents.executeJavaScript('hud3d.stats(1)');const a=cpu(),t=Date.now();await wait(s.cpu);const b=cpu(),T=(Date.now()-t)/1000;const m={};let sum=0;for(const k in b){m[k]=+((b[k]-(a[k]||0))/T*100).toFixed(1);sum+=m[k]}m.percentOfOneCore=+sum.toFixed(1);out.push([s.name,await w.webContents.executeJavaScript('JSON.stringify(hud3d.stats())'),m])}
  else await wait(s.wait||0);if(s.shot){const i=await w.webContents.capturePage();fs.writeFileSync(path.join(job.dir,s.shot+'.png'),i.toPNG())}}catch(e){out.push(['error',s.shot||'',String(e)])}}
 fs.writeFileSync(path.join(job.dir,'log.json'),JSON.stringify({out,log},null,1));app.exit(0)});
