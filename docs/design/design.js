// Offline interaction study. No native bridge, game access or real input.
'use strict';
const $=q=>document.querySelector(q), dialog=$('#dialog'), copy=structuredClone;
const paths={
 plus:'M12 5v14M5 12h14',x:'M6 6l12 12M18 6 6 18',right:'M9 5l7 7-7 7',down:'M5 9l7 7 7-7',up:'M5 15l7-7 7 7',arrow:'M4 12h16m-5-5 5 5-5 5',
 axes:'M3 3l17 18M21 3 4 21M5 6Q3 8 2 12q7 0 10-10-4 0-7 4zM19 6q2 2 3 6-7 0-10-10 4 0 7 4z',
 star:'M12 2l2.8 7.2L22 12l-7.2 2.8L12 22l-2.8-7.2L2 12l7.2-2.8ZM5 3v4M3 5h4m11 12v4m-2-2h4',bow:'M4 4q16 0 16 16L4 4zm-1 17L21 3m-6 0h6v6M3 16v5h5',shield:'M12 2 4 5v6q0 6 8 11 8-5 8-11V5zM12 6v11M8 10h8',
 help:'M22 12A10 10 0 1 1 2 12a10 10 0 1 1 20 0M9 9a3 3 0 1 1 5 2q-2 1-2 3M12 17v.3',settings:'M9 4l1-2h4l1 2 2 1 2-.2 2.2 3.6L20 11v2l1.2 2.6-2.2 3.6-2-.2-2 1-1 2h-4l-1-2-2-1-2 .2-2.2-3.6L4 13v-2L2.8 8.4 5 4.8 7 5ZM15.4 12A3.4 3.4 0 1 1 8.6 12a3.4 3.4 0 1 1 6.8 0',
 display:'M4 4h16q2 0 2 2v9q0 2-2 2H4q-2 0-2-2V6q0-2 2-2ZM8 21h8m-4 0v-4',edit:'M4 16 16.5 3.5a2.83 2.83 0 0 1 4 4L8 20l-5 1zM14 6l4 4',
 keys:'M4 5h16q2 0 2 2v10q0 2-2 2H4q-2 0-2-2V7q0-2 2-2ZM6 9h.2m3.8 0h.2m3.8 0h.2m3.8 0h.2M6 12h.2m3.8 0h.2m3.8 0h.2m3.8 0h.2M9 15h6',
 combo:'m4 19 7-7m2-2 7-7v5l-9 9-4-4 9-9h4M3 15l6 6M4 4v4l4 4m-4-8h4l4 4m4 8 5 5m-6 0 6-6',hold:'M5 9a7 7 0 1 1 14 0v6a7 7 0 0 1-14 0ZM5 10h14m-7 0V2m3.5 3v2',repeat:'M3 11V9q0-4 4-4h13m-4-3 4 3-4 3m5 5v2q0 4-4 4H4m4-3-4 3 4 3',tap:'M5 4l14 7-6 2-2 6zM14 14l6 6M3 13l-1 1M12 3l2-1M3 9H1',
 play:'M6 3.5v17L20 12z',stop:'M5 5h14v14H5z',more:'M5 11a1 1 0 1 1 0 2 1 1 0 1 1 0-2m7 0a1 1 0 1 1 0 2 1 1 0 1 1 0-2m7 0a1 1 0 1 1 0 2 1 1 0 1 1 0-2',copy:'M8 8h13v13H8ZM4 16H3V3h13v1',trash:'M3 6h18M6 6l1 15h10l1-15M9 6V3h6v3m-5 4v7m4-7v7',check:'M4 12l5 5L20 6',refresh:'M3 10A9 9 0 1 1 5 18M3 4v6h6',clock:'M22 12A10 10 0 1 1 2 12a10 10 0 1 1 20 0M12 6v6l4 2',record:'M21 12A9 9 0 1 1 3 12a9 9 0 1 1 18 0M16 12a4 4 0 1 1-8 0 4 4 0 1 1 8 0',light:'M8 16c0-4-3-4-3-8a7 7 0 0 1 14 0c0 4-3 4-3 8zM9 19h6m-5 3h4',
};
const svg=(i,cls='')=>`<svg class="${cls}" viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="1.65" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="${paths[i]}"/></svg>`;
const logo=`<svg viewBox="0 0 48 52" aria-hidden="true"><defs><linearGradient id="gold" x2="0" y2="1"><stop stop-color="#ffe0a4"/><stop offset="1" stop-color="#b08144"/></linearGradient></defs><path fill="url(#gold)" fill-rule="evenodd" d="M24 0l4 7 13 7-8 2-9-6-9 6-8-2 13-7zM2 9l2 19 15 14-5-11-5-6-1-7 10 4 6 30 6-30 10-4-1 7-5 6-5 11 15-14 2-19-7 6-15 4-15-4z"/><path d="M24 11l4 6-4 13-4-13z" fill="#da7246"/></svg>`;
const esc=x=>String(x).replaceAll('&','&amp;').replaceAll('<','&lt;').replaceAll('>','&gt;').replaceAll('"','&quot;').replaceAll("'",'&#39;');
const btn=(cmd,txt,ic='',cls='',title='')=>`<button type="button" data-do="${cmd}" class="${cls}" ${title?`aria-label="${esc(title)}" title="${esc(title)}"`:''}>${ic?svg(ic):''}${txt}</button>`;
const icon=(cmd,ic,title)=>btn(cmd,'',ic,'icon',title);
const toggle=(cmd,on,title)=>`<button class="switch" data-do="${cmd}" role="switch" aria-checked="${on}" aria-label="${esc(title)}"><i></i></button>`;
const badge=k=>`<kbd>${esc(k)}</kbd>`, field=(title,html)=>`<div class="field"><span>${title}</span>${html}</div>`;
const text=(name,value,placeholder='',max=20)=>`<input aria-label="${name}" placeholder="${placeholder}" data-field="${name}" maxlength="${max}" value="${esc(value)}">`;
const num=(name,n,max=60000,min=0)=>`<input type="number" aria-label="${name}" data-field="${name}" value="${n}" min="${min}" max="${max}">`;
const keys=['右键','左键','中键','侧键 1','侧键 2',...'1234567890ABCDEFGHIJKLMNOPQRSTUVWXYZ','空格','Shift','Ctrl','Alt','Tab','滚轮上','滚轮下',...Array.from({length:12},(_,n)=>'F'+(n+1))];
const triggers=[...keys.slice(-12),'中键','侧键 1','侧键 2',...'ABCDEFGHIJKLMNOPQRSTUVWXYZ1234567890','空格','Tab'];
const opts=(values,sel)=>values.map(k=>`<option ${sel===k?'selected':''}>${esc(k)}</option>`).join('');
const step=(key,ms=40,gap=60)=>({key,ms,gap});
const action=(mode,key,period=100)=>({mode,period,steps:[step(key)],delay:0});
const binding=(name,hot,rows)=>({name,hot,rows,on:true});
const defaults=()=>({overlay:true,active:0,selected:0,plans:[
 {name:'蛮子速刷',icon:'axes',target:'Diablo IV.exe',binds:[binding('一键速刷','F1',[
 {...action('repeat','2',1000),steps:['2','3','4','左键'].map(k=>step(k,1,4))},action('hold','右键'),{...action('repeat','F',10),steps:[step('F',1)]},{...action('repeat','1',1500),steps:[step('1',1)]}]),binding('一键回城','F2',[action('tap','T')])]},
 {name:'法师推层',icon:'star',target:'Diablo IV.exe',binds:[binding('护盾与增益','F1',[action('repeat','1',3000),action('repeat','2',5000)]),binding('持续施法','F3',[action('hold','右键')])]},
 {name:'游侠日常',icon:'bow',target:'Diablo IV.exe',binds:[binding('自动交互','F1',[action('repeat','F')]),binding('持续射击','F2',[action('hold','左键')])]}
]});
const store='d4-concept-dec-v1';let data=defaults();try{data=JSON.parse(localStorage.getItem(store))||data}catch{}
let saved=true,closed=new Set([1]),playing=new Map(),toastTimer,draft={},capture=null,menuIndex=0;
const plan=()=>data.plans[data.selected];
const persist=()=>{try{localStorage.setItem(store,JSON.stringify(data))}catch{saved=false}};
function toast(msg){$('#toast').textContent=msg;clearTimeout(toastTimer);toastTimer=setTimeout(()=>$('#toast').textContent='',2500)}
const endless=b=>b.rows.some(r=>r.mode!=='tap');
const duration=r=>r.steps.reduce((n,s,i)=>n+s.ms+(i===r.steps.length-1?0:s.gap),0);
const clock=n=>n>=1000&&n%100===0?`${n/1000} 秒`:`${n} 毫秒`;
const rhythm=r=>r.mode==='hold'?'持续按住':r.mode==='tap'?'执行一次':`每 <b>${clock(r.period)}</b> 一次`;
const kind=r=>r.mode==='hold'?'hold':r.steps.length>1?'combo':r.mode;
const labels={hold:'长按',combo:'连招',tap:'单击',repeat:'连按'};
const summary=r=>r.steps.map(s=>s.key).join(' → ');
function line(r,i,j){return `<button data-do="row:${i}:${j}" class="editable" title="编辑${esc(summary(r))}"><span class="type">${svg(kind(r))}${labels[kind(r)]}</span><span class="keychain">${r.steps.slice(0,6).map(s=>badge(s.key)).join(svg('arrow'))}${r.steps.length>6?` 等 ${r.steps.length} 步`:''}</span><span class="period">${r.delay?`<small>延迟 ${clock(r.delay)} · </small>`:''}${rhythm(r)}</span>${svg('edit','pen')}<span class="playline ${r.mode==='hold'?'holding':''}" style="--pulse:${Math.max(450,r.period)}ms"></span></button>`}
function card(b,i){let show=!closed.has(i),run=playing.has(i);return `<section class="card ${run?'running':''} ${b.on?'':'off'}"><div class="head">
 ${btn('bind:'+i,esc(b.hot),'','trigger','修改快捷键 '+b.hot)}<button class="meta grow" data-do="fold:${i}" aria-expanded="${show}"><strong class="clip">${esc(b.name)}${run?'<span class="pulse">预览中</span>':''}</strong><span class="clip">${show?'':b.rows.length===1?esc(summary(b.rows[0]))+' · ':b.rows.length+' 个动作 · '}${endless(b)?'按一次开启，再按一次停止':'按一次执行一次'}</span></button>
 <div class="tools">${btn('play:'+i,run?'停止':'预览',run?'stop':'play','preview border')}<span class="vline"></span>${toggle('switch:'+i,b.on,'启用'+b.name)}${icon('options:'+i,'more','管理'+b.name)}${icon('fold:'+i,show?'up':'down',show?'收起':'展开')}</div></div>
 ${show?`<div class="body">${b.rows.map((r,j)=>line(r,i,j)).join('')}${btn('row:'+i+':-1','添加同时执行的动作','plus','plus')}</div>`:''}</section>`}
const presets=[['repeat','自动连按','每 100 毫秒按一次 F','自动交互','F'],['hold','持续按住','一直按住鼠标右键','持续按住','右键'],['combo','按顺序连招','依次按下 2、3、4','一键连招','2']];
function choices(){return `<div class="choices">${presets.map(([ic,title,hint],i)=>btn('preset:'+i,`<b>${title}</b><small>${hint}</small><span class="accent">选择${svg('arrow')}</span>`,ic,'choice')).join('')}</div>`}
function render(reset=false){let y=reset?0:($('.scroll')?.scrollTop||0),p=plan(),active=data.active===data.selected;
 $('#app').innerHTML=`<aside><div class="brand">${logo}<div>D4 <span>Helper</span></div></div><div class="side-label">我的方案 ${icon('new','plus','新建方案')}</div>
 <div>${data.plans.map((s,i)=>btn('select:'+i,`<span class="grow clip">${esc(s.name)}</span>${data.active===i?'<i class="dot green" title="已启用"></i>':''}`,s.icon,'profile '+(i===data.selected?'selected':''))).join('')}</div>
 <div class="side-bottom"><div class="tipbox"><div class="row">${svg('light','accent')}第一次使用？</div><p>从一个简单的连按或长按开始，试试自己的快捷键。</p>${btn('fresh','从零试一遍 '+svg('arrow'))}</div>${btn('help','使用帮助','help')}${btn('settings','偏好设置','settings')}</div></aside>
 <main><div class="topline">${logo.replaceAll('gold','compactgold')}<select id="planpick" aria-label="我的方案">${opts(data.plans.map(p=>p.name),p.name)}</select>${icon('new','plus','新建方案')}${btn('fresh','从零试一遍','','quiet')}${icon('settings','settings','偏好设置')}${icon('help','help','使用帮助')}</div><div class="scroll"><header class="hero"><div class="eyebrow ${active?'':'inactive'}"><i class="dot"></i>${active?'已启用':'未启用 · 正在查看'}</div><div class="page-title"><h1 class="clip">${esc(p.name)}</h1>${icon('scheme','more','管理方案')}${active?'':btn('activate','启用此方案','','solid activate')}</div><div class="hero-sub">${btn('target','<span>'+esc(p.target)+'</span> '+svg('down'),'display','target','目标游戏')}</div></header>
 <div class="inside">${p.binds.length?`<div class="bar"><div class="row"><h2>快捷键</h2><span class="count">${p.binds.length}</span></div><div class="tools">${btn('record','模拟录制','record','quiet')}${btn('add','添加快捷键','plus','solid')}</div></div>${p.binds.map(card).join('')}`:`<div class="empty"><h2>想让一个键帮你做什么？</h2><p class="muted">先选一个动作，下一步就能设置快捷键。</p>${choices()}${btn('blank','自己设置','plus','border')} ${btn('record','模拟录制','record','quiet')}</div>`}</div></div>
 <div class="bottom"><div class="row">${svg('shield')}交互原型 · 不发送真实按键</div><div class="row"><span class="saved">${saved?'更改已保存在本机':'仅本次预览有效'}</span>${btn('stop',badge('Pause')+' 全部停止')}</div></div></main>`;
 $('.scroll').scrollTop=y;overlay();
}
function overlay(){const entries=Array.from(playing.keys()).map(i=>plan().binds[i]);$('#live').innerHTML=entries.length&&data.overlay?`<div class="ribbon"><div class="between">${esc(plan().name)}<small>浮层预览</small></div>${entries.map(b=>`<div class="row">${badge(b.hot)}<span class="grow clip">${esc(b.name)}</span><i class="dot green"></i></div>`).join('')}<small>Pause 停止全部</small></div>`:''}
function stop(i){clearTimeout(playing.get(i));playing.delete(i)}
function stopAll(){[...playing.keys()].forEach(stop);overlay()}
function preview(i){let b=plan().binds[i];if(!b.on)return toast('请先打开这条快捷键的开关');if(playing.has(i)){stop(i)}else{closed.delete(i);playing.set(i,endless(b)?null:setTimeout(()=>{stop(i);render();toast('已模拟执行一次')},Math.max(950,...b.rows.map(r=>duration(r)+r.delay))))}render()}
function change(note,reset=false){stopAll();dialog.close();persist();render(reset);if(note)toast(note)}
function popup(title,body,save='',label='完成',wide=480,extra=''){
 capture=null;dialog.style.width=wide+'px';dialog.innerHTML=`<div class="dhead"><h2>${title}</h2>${icon('close','x','关闭')}</div><div class="dbody">${body}</div><div class="formerror" role="alert"></div>${save?`<div class="dfoot">${extra}<span class="grow"></span>${btn('close','取消')}${btn(save,label,'','solid')}</div>`:''}`;
 if(!dialog.open)dialog.showModal();dialog.scrollTop=0;
}
const error=t=>$('.formerror').textContent=t;
function ask(title,msg,yes,txt='删除'){popup(title,`<p>${msg}</p>`,yes,txt);$('.dfoot .solid').classList.add('danger')}
const val=k=>dialog.querySelector(`[data-field="${k}"]`)?.value.trim();
function planForm(edit=false){popup(edit?'修改方案名称':'新建方案',field('方案名称',text('方案名称',edit?plan().name:'','例如 野蛮人 · 打首领'))+`<p>${edit?'快捷键和动作会保留。':'新方案从空白开始。原来的方案会保留，直到你主动切换。'}</p>`,edit?'rename':'create',edit?'保存':'开始设置');$('dialog input').select()}
function unique(base){let s=base,n=1;while(data.plans.some(p=>p.name===s))s=base+' '+(++n);return s}
function select(i){stopAll();data.selected=i;closed=new Set(plan().binds.map((_,n)=>n).slice(1));change('',true)}
function planMenu(){popup('管理方案',`<div class="menu">${btn('editplan','修改名称','edit')}${btn('copyplan','复制方案','copy')}${btn('target','目标游戏','display')}${btn('delplan','删除方案','trash','danger')}</div>`,null,'',355)}
function keyPicker(hot){return `<div class="row"><select aria-label="启动快捷键" data-field="hot">${opts(triggers,hot)}</select>${btn('capture','按键录入','keys','border')}</div>`}
function editBind(i){let b=plan().binds[i];menuIndex=i;popup('修改快捷键',field('名称',text('名称',b.name))+field('启动快捷键',keyPicker(b.hot))+`<div class="hint">${svg('light')}一条快捷键可以同时控制多个动作。</div>`,'savebind','保存')}
function validHot(i){let hot=val('hot'),other=plan().binds.find((b,n)=>b.hot===hot&&i!==n);if(!val('名称')){error('请填写名称');return false}if(other){error(hot+' 已被「'+other.name+'」使用，请换一个键');return false}return true}
function freeHot(){return triggers.find(k=>!plan().binds.some(b=>b.hot===k))||'F1'}
function start(i,j,preset=-1){let r=j>=0?copy(plan().binds[i].rows[j]):action('repeat','F');let name='我的快捷键';if(preset>=0){let [kind,,,label,k]=presets[preset];name=label;r=action(kind==='combo'?'tap':kind,k);if(kind==='combo')r.steps=['2','3','4'].map(k=>step(k))}
 if(preset===-2){name='录制的连招';r=action('tap','1');r.steps=[step('1',50,90),step('2',60,140),step('右键',240)]}
 draft={i,j,r,hot:freeHot(),name,adv:preset===-2,record:preset===-2};editor()}
function editor(){const {i,j,r,name,hot,adv,record}=draft;const hold=r.mode==='hold';const count=r.steps.length;
 let body=record?'<p>这是模拟录制得到的三个动作，可修改后保存。原型不会采集键鼠输入。</p>':'';
 body+=i===-1?`<div style="display:grid;grid-template-columns:1fr 1.1fr;gap:16px;align-items:start">${field('名称',text('名称',name))}${field('启动快捷键',keyPicker(hot))}</div>`:`<p>与 ${badge(plan().binds[i].hot)} 「${esc(plan().binds[i].name)}」中的其他动作同时开始。</p>`;
 body+=field('执行方式',`<div class="pills">${[['tap','执行一次'],['repeat','自动连按'],['hold','持续按住']].map(([m,t])=>btn('mode:'+m,t,'',r.mode===m?'on':'')).join('')}</div>`);
 body+=field(hold?'按住哪个键？':count===1?'按哪个键？':'按键顺序',`<div class="keychain">${r.steps.map((s,n)=>btn('pick:'+n,badge(s.key),'','','修改第 '+(n+1)+' 个按键')).join(svg('arrow'))}${hold||count>=12?'':btn('addkey','再加一个键','plus','addkey')}</div><div id="picker"></div>`);
 if(r.mode==='repeat')body+=field(r.steps.length>1?'多久执行一轮？':'多久按一次？',`<div class="row">每 ${num('周期',r.period,3600000,1)} 毫秒 ${[100,500,1000].map(n=>btn('interval:'+n,clock(n),'','border small')).join('')}</div>`);
 body+=`<div class="notice" id="explain"></div>${btn('advanced',(adv?'收起':'展开')+'精细设置',adv?'up':'down','adv')}`;
 if(adv)body+=`<div class="advanced"><div class="row">开始前等待 ${num('delay',r.delay)} 毫秒</div>${hold?'':`<small>从左到右依次执行。间隔指松开当前键后，到按下下一键的等待时间。</small>${r.steps.map((s,n)=>`<div class="step"><select aria-label="第 ${n+1} 步" data-field="key${n}">${opts(keys,s.key)}</select>按住 ${num('ms'+n,s.ms,60000,1)} 毫秒 ${n<count-1?`再等 ${num('gap'+n,s.gap)} 毫秒`:'<span class="grow"></span>'}${n?icon('left:'+n,'up','前移'):''}${count>1?icon('remove:'+n,'trash','移除'):''}</div>`).join('')}<div id="sum" class="small"></div>`}</div>`;
 popup(i<0?'添加快捷键':j<0?'添加同时执行的动作':'编辑动作',body,'saverow',i<0?'创建快捷键':j<0?'添加动作':'保存',595,j<0?'':btn('delrow','移除动作','trash','danger'));describe()}
function read(){let {i,r,adv}=draft;if(i<0){draft.name=val('名称');draft.hot=val('hot')}if(r.mode==='repeat')r.period=Number(val('周期'));if(adv){r.delay=Number(val('delay'));if(r.mode!=='hold')r.steps.forEach((s,n)=>{s.key=val('key'+n);s.ms=Number(val('ms'+n));if(n+1<r.steps.length)s.gap=Number(val('gap'+n))})}}
function describe(){let {i,r}=draft,hot=i<0?draft.hot:plan().binds[i].hot,repeat=r.mode==='repeat';let s=summary(r);$('#explain').textContent=`按下 ${hot}，${r.delay?'等待 '+clock(r.delay)+'，':''}${r.mode==='hold'?'一直按住 '+s:repeat?'每 '+clock(r.period)+(r.steps.length>1?' 执行一轮 ':' 按一次 ')+s:'执行一次 '+s}。${r.mode==='tap'?'':'再按 '+hot+' 停止。'}`;
 if($('#sum'))$('#sum').textContent=`一轮动作共 ${duration(r)} 毫秒${repeat?'，下轮前等待 '+Math.max(0,r.period-duration(r))+' 毫秒':''}`}
function saveRow(){read();let {i,j,r,name,hot}=draft;if(i<0&&!validHot(-1))return;
 if([...dialog.querySelectorAll('input[type=number]')].some(q=>!q.value||!q.checkValidity()))return error('请检查时长，用整数填写有效的毫秒数');
 if(r.mode==='repeat'&&r.period<duration(r))return error(`一轮动作需要 ${duration(r)} 毫秒。请调大周期，或在精细设置中缩短按住时间。`);
 if(r.mode==='hold'&&r.steps[0].key.startsWith('滚轮'))return error('滚轮不能持续按住，请换个按键');
 if(i===-1){i=plan().binds.length;plan().binds.push(binding(name,hot,[r]))}else if(j<0)plan().binds[i].rows.push(r);else plan().binds[i].rows[j]=r;
 closed.delete(i);change('已保存，可以点击预览试一试');document.querySelectorAll('.card')[i].scrollIntoView({block:'nearest'})}
function help(){popup('使用帮助',[
 ['keys','先设置快捷键','点击「添加快捷键」，选择自动连按、持续按住或按顺序连招。点金色键帽可以更换启动键。'],
 ['repeat','同时做，还是按顺序做？','同一行中的按键从左到右依次执行。点「添加同时执行的动作」另起一行，每行都按自己的节奏运行。'],
 ['play','试一下效果','点预览，或在此页面按对应快捷键。再按一次停止持续动作，Pause 停止全部。进度线只示意节奏，短周期会放慢展示。'],
 ['shield','这是一份设计原型','页面只模拟操作，数据保存在当前浏览器中。不会读写助手的实际配置，不会监听系统快捷键或向游戏发送输入。']].map(([ic,t,s])=>`<div class="help">${svg(ic)}<div><b>${t}</b><p>${s}</p></div></div>`).join(''),'close','知道了')}
function prefs(){popup('偏好设置',`<div class="between"><div><b>浮层预览</b><p class="small">模拟运行时显示正在执行的快捷键</p></div>${toggle('overlay',data.overlay,'浮层预览')}</div><div class="between"><div>全部停止</div>${badge('Pause')}</div><div class="between"><div>切出目标窗口时自动停止</div><span class="green">始终开启</span></div><div class="notice">原型仅模拟预览。重置只会清除这里的体验数据。</div>`,'close','完成',480,btn('reset','重置演示','refresh','quiet'))}
function dispatch(cmd){let [op,a,b]=cmd.split(':'),i=+a,j=+b,p=plan(),bind=p.binds[i],m=menuIndex,r=draft.r;
 if(!dialog.open&&!['play','fold','stop'].includes(op)&&playing.size){stopAll();render()}
 switch(op){
 case 'close':dialog.close();break;
 case 'new':planForm();break;
 case 'fresh':{let n=data.plans.findIndex(p=>p.name.startsWith('我的第一个方案')&&!p.binds.length);if(n<0){n=data.plans.length;data.plans.push({name:unique('我的第一个方案'),icon:'shield',target:'Diablo IV.exe',binds:[]})}select(n);break}
 case 'help':help();break;
 case 'settings':prefs();break;
 case 'reset':ask('恢复初始示例？','你在这个原型里添加的方案和调整会被清除。实际游戏配置不受影响。','resetok','恢复示例');break;
 case 'resetok':data=defaults();select(0);break;
 case 'overlay':data.overlay=!data.overlay;persist();prefs();break;
 case 'select':select(i);break;
 case 'activate':if(!p.binds.some(x=>x.on))return toast('请先添加并打开一条快捷键');data.active=data.selected;change('已切换到「'+p.name+'」');break;
 case 'scheme':planMenu();break;
 case 'editplan':planForm(true);break;
 case 'rename':case 'create':{let name=val('方案名称');if(!name||data.plans.some((q,n)=>q.name===name&&(op==='create'||n!==data.selected)))return error('请输入一个未使用的方案名称');if(op==='create'){data.plans.push({name,icon:'shield',target:'Diablo IV.exe',binds:[]});select(data.plans.length-1)}else{p.name=name;change('已重命名')}break}
 case 'copyplan':data.plans.push({...copy(p),name:unique(p.name+' 副本')});select(data.plans.length-1);break;
 case 'delplan':if(data.selected===data.active)return error('请先启用其他方案，再删除这套方案。');ask('删除方案？',`「${esc(p.name)}」和其中的 ${p.binds.length} 条快捷键将一起删除。`,'deleteplan');break;
 case 'deleteplan':data.plans.splice(data.selected,1);if(data.active>data.selected)data.active--;select(data.active);break;
 case 'target':popup('目标游戏',field('游戏进程名',text('进程名',p.target,'Diablo IV.exe',64))+'<p>设计中，只有这个游戏处于前台时才会执行按键。切出游戏会立即停止并松开所有按键。</p>','savetarget','保存');break;
 case 'savetarget':if(!/^[^\\/:*?"<>|]+\.exe$/i.test(val('进程名')))return error('请填写以 .exe 结尾的进程名');p.target=val('进程名');change('已更新目标游戏');break;
 case 'stop':stopAll();render();toast('已停止全部预览');break;
 case 'fold':if(closed.has(i))closed.delete(i);else closed.add(i);render();break;
 case 'switch':bind.on=!bind.on;change(bind.on?'已开启这条快捷键':'已停用这条快捷键');break;
 case 'play':preview(i);break;
 case 'add':popup('想让一个键帮你做什么？',choices()+`<div class="between">${btn('blank','自己设置','plus','border')}${btn('record','模拟录制','record','quiet')}</div>`,null,'',598);break;
 case 'preset':start(-1,-1,i);break;
 case 'blank':start(-1,-1);break;
 case 'record':popup('模拟录制',`<p>正式版将在游戏中录下你的操作，结束后可以直接修改。这里使用一段示例演示录制结果。</p><div class="keychain">${['1','2','右键'].map(badge).join(svg('arrow'))}</div>`,'showrecord','查看录制结果');break;
 case 'showrecord':start(-1,-1,-2);break;
 case 'row':start(i,j);break;
 case 'bind':editBind(i);break;
 case 'capture':capture=true;$('[data-do=capture]').textContent='请按一个键';break;
 case 'savebind':if(!validHot(m))return;p.binds[m].hot=val('hot');p.binds[m].name=val('名称');change('快捷键已更新');break;
 case 'options':menuIndex=i;popup(esc(bind.name),`<div class="menu">${btn('bind:'+i,'修改名称和快捷键','edit')}${btn('duplicate','复制到新快捷键','copy')}${btn('delete','删除快捷键','trash','danger')}</div>`,null,'',360);break;
 case 'duplicate':{let hot=freeHot();if(p.binds.some(b=>b.hot===hot))return error('没有空闲按键');let original=p.binds[m];p.binds.push({...copy(original),hot,name:original.name+' 副本'});closed.delete(p.binds.length-1);change('已复制到 '+hot);$('.card:last-child').scrollIntoView({block:'nearest'});break}
 case 'delete':ask('删除快捷键？',`确定删除 ${esc(p.binds[m].hot)}「${esc(p.binds[m].name)}」和里面的动作？`,'deleteok');break;
 case 'deleteok':p.binds.splice(m,1);closed.clear();change('已删除');break;
 case 'delrow':if(p.binds[draft.i].rows.length===1){menuIndex=draft.i;dispatch('delete')}else ask('移除动作？','将移除「'+esc(summary(r))+'」，同一个快捷键下的其他动作会保留。','delrowok','移除');break;
 case 'delrowok':p.binds[draft.i].rows.splice(draft.j,1);change('已移除动作');break;
 case 'pick':read();$('#picker').innerHTML=`<div class="row" style="margin-top:5px"><select data-field="picked" aria-label="选择按键">${opts(r.mode==='hold'?keys.filter(k=>!k.startsWith('滚轮')):keys,r.steps[i].key)}</select>${btn('picked:'+i,'确定','check','border')}</div>`;$('#picker select').focus();break;
 case 'picked':read();r.steps[i].key=val('picked');editor();break;
 case 'addkey':read();r.steps.push(step(String(r.steps.length%9+1)));if(r.mode==='repeat')r.period=Math.max(duration(r),r.period);editor();dispatch('pick:'+(r.steps.length-1));break;
 case 'mode':read();if(a==='hold'&&r.mode!=='hold'&&r.steps.length>1){draft.multi=r.steps;r.steps=[copy(r.steps[0])]}else if(a!=='hold'&&r.mode==='hold'&&draft.multi){r.steps=draft.multi;draft.multi=null}r.mode=a;if(a==='repeat')r.period=Math.max(r.period,duration(r));editor();break;
 case 'left':read();[r.steps[i-1],r.steps[i]]=[r.steps[i],r.steps[i-1]];editor();break;
 case 'remove':read();r.steps.splice(i,1);editor();break;
 case 'interval':read();r.period=i;editor();break;
 case 'advanced':read();draft.adv=!draft.adv;editor();if(draft.adv)$('.dbody').scrollTop=$('.dbody').scrollHeight;break;
 case 'saverow':if($('#picker select')){const n=Number($('#picker button').dataset.do.split(':')[1]);r.steps[n].key=val('picked');if(draft.adv&&r.mode!=='hold')$(`[data-field="key${n}"]`).value=val('picked')}saveRow();break;
 }}
document.addEventListener('change',e=>{if(e.target.id==='planpick')select(e.target.selectedIndex)});
document.addEventListener('click',e=>{let button=e.target.closest('[data-do]');if(button)dispatch(button.dataset.do);else if(e.target===dialog){let z=dialog.getBoundingClientRect();if(e.clientX<z.left||e.clientX>z.right||e.clientY<z.top||e.clientY>z.bottom)dialog.close()}});
dialog.addEventListener('input',e=>{if($('.formerror'))error('');if($('#explain')){read();if(e.target.dataset.field==='picked'){const i=Number($('#picker button').dataset.do.split(':')[1]);draft.r.steps[i].key=e.target.value;editor()}else describe()}});
dialog.addEventListener('close',()=>{capture=null});
document.addEventListener('keydown',e=>{if(e.ctrlKey||e.altKey||e.metaKey||e.repeat)return;let key=e.key===' '?'空格':e.key==='Tab'?'Tab':e.key.toUpperCase();if(key==='PAUSE'){e.preventDefault();dispatch('stop');return}
 if(dialog.open){if(capture&&key!=='ESCAPE'){e.preventDefault();if(!triggers.includes(key))return error('请使用字母、数字或功能键');$('[data-field=hot]').value=key;$('[data-do=capture]').innerHTML=svg('keys')+'按键录入';capture=null;error('');if($('#explain')){read();describe()}return}if(e.key==='Enter'&&e.target.tagName==='INPUT')$('.dfoot .solid')?.click();return}
 if(key==='Tab'||(key==='空格'&&e.target.closest('button,select')))return;let i=plan().binds.findIndex(b=>b.hot===key);if(i>=0){e.preventDefault();preview(i)}else if(key==='ESCAPE'&&playing.size)dispatch('stop')});
document.addEventListener('auxclick',e=>{if(dialog.open)return;const i=plan().binds.findIndex(b=>b.hot===({1:'中键',3:'侧键 1',4:'侧键 2'})[e.button]);if(i>=0){e.preventDefault();preview(i)}});
window.addEventListener('blur',()=>{if(playing.size){stopAll();render()}});
render();
