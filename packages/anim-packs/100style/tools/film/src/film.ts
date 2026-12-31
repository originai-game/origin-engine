import {og,defineSystem} from '@origingame/engine';
// LOCK=0: retarget only. LOCK=1: the same clips and graph with the small foot lock. WALK=walk|brisk
const {VIEW='three',PROBE,LOCK='1',WALK='walk',RUN,SOLO,HZ='60'}=process.env,hz=Number(HZ),side=VIEW==='side';
function ok(r:any){if(!r.ok)throw Error(r.reason);return r.value}
type Body={e:any,key:string,off:number,k:number,speed:number,yaw:number,state:string,t:number,feet:number[],idx:number[],turnFrom:number,fore:number,left:number,was:any,taps:any[]};
const bodies:Body[]=[];let mid={x:0,z:0};
// seconds, commanded speed, commanded heading
const Q=Math.PI/2,PLAN=process.env.RUNS?[[0,0,0],[1,3.6,0],[4.2,0,0],[5.6,1.4,0],[7.4,3.6,0],[9.4,1.4,0],[10.6,0,0]]:process.env.STEADY?[[0,0,0],[.6,Number(process.env.STEADY),0]]:[[0,0,0],[1.2,1.4,0],[4.4,3.6,0],[6.6,0,0],[8.4,1.4,0],[10.1,0,0],[11.6,1.4,Q],[14.4,1.4,2*Q],[16.2,0,2*Q]];
const NAMES=['idle','start','move','stopL','stopR','turn'],LEAD=Number(process.env.LEAD||.1),BRAKE=4.5,RATE={stop:1.5,turn:1.3};
const wrap=(a:number)=>Math.atan2(Math.sin(a),Math.cos(a));
const drive=defineSystem('Drive',{writes:[og.Transform,og.AnimationGraph,og.Skeleton]},(_,time,w)=>{if(SOLO)return;
 const T=time.tick/hz,dt=1/hz,[,go,want]=PLAN.findLast(p=>T>=p[0])!;
 for(const b of bodies){
  const g=ok(w.get(b.e,og.AnimationGraph)),tr=ok(w.get(b.e,og.Transform)),now=NAMES[g.state];
  if(now!==b.state){if(b.state==='turn'&&now==='move')b.left=.14;b.state=now}
  const p={x:tr.position.x,y:0,z:tr.position.z},f=og.transform.toHeading?og.transform.toHeading(tr.quaternion):Math.atan2(2*(tr.quaternion.w*tr.quaternion.y),1-2*tr.quaternion.y**2);
  const params:any={go:go>0?1:0,turn:0,stop:0,speed:0};
  const err=wrap(want-f),turning=b.state==='turn'||b.left>0;
  if(turning){ // the recording moves and turns the body
   b.left=Math.max(0,b.left-dt);b.yaw=f;b.speed=go;params.speed=go;
   const v=Math.hypot(p.x-b.was.x,p.z-b.was.z)/dt;if(b.left<=0&&b.state!=='turn'){ok(w.set(b.e,og.Skeleton,{rootMotion:'off'}))}
   b.speed=v;
  }else{
   if(b.state==='idle'&&go>0&&Math.abs(err)>.8){params.turn=1;ok(w.set(b.e,og.Skeleton,{rootMotion:'planar'}));}
   else{
    const stopping=go===0&&b.speed>0&&b.speed<=1.5;
    b.speed=go>b.speed?Math.min(go,b.speed+8*dt):Math.max(go,b.speed-(b.speed<=1.5&&go===0?BRAKE:8)*dt);
    b.yaw+=Math.max(-2.4*dt,Math.min(2.4*dt,wrap(want-b.yaw)));
    const at=b.feet.map(i=>ok(og.anim.getNodeMatrix(w,b.e,i)).elements[14]),fore=at[0]-at[1];if(stopping)params.stop=fore+(fore-b.fore)*hz*LEAD>0?1:-1;b.fore=fore;
    p.x+=b.speed*Math.sin(b.yaw)*dt;p.z+=b.speed*Math.cos(b.yaw)*dt;params.speed=b.speed;
    ok(w.set(b.e,og.Transform,{position:p,quaternion:og.transform.fromHeading(b.yaw)}));
   }
  }
  b.was={x:p.x,z:p.z};ok(og.anim.setParams(w,b.e,params));
 }
});
const cam=defineSystem('Cam',{phase:'late',reads:[og.Transform,og.AnimationGraph,og.Skeleton,og.FootLock],writes:[og.Camera]},(_,time,w)=>{
 const P=bodies.map(b=>ok(w.get(b.e,og.Transform)).position);mid={x:(P[0].x+P[1].x)/2,z:(P[0].z+P[1].z)/2};
 const c=ok(w.resource(og.Camera));c.position={x:mid.x+(side?6.2:3.7),y:side?1:1.4,z:mid.z+(side?0:4.4)};c.quaternion=og.transform.lookAt(c.position,{x:mid.x,y:.9,z:mid.z});c.fov=30;
 if(PROBE)for(const b of bodies){const p=ok(w.get(b.e,og.Transform)),m=b.idx.map(i=>Array.from(ok(og.anim.getNodeMatrix(w,b.e,i)).elements));console.log('FILM '+JSON.stringify([time.tick/hz,b.key,b.state,p.position.x,p.position.z,Math.atan2(2*p.quaternion.w*p.quaternion.y,1-2*p.quaternion.y**2),m.map(x=>x.slice(12,15)),b.speed,b.taps.map(l=>ok(w.get(l,og.FootLock)).planted)]))}
});
export default og.game({tick:hz,seed:1,systems:[drive,cam],start(w){
 const floor=ok(w.spawn({position:{x:0,y:-.25,z:0}}));ok(w.insert(floor,og.Collider,{shape:'box',size:{x:100,y:.5,z:100}}));
 const sun=ok(w.spawn({quaternion:og.transform.lookAt({x:0,y:0,z:0},{x:-.52,y:-.85,z:-.63})}));ok(w.insert(sun,og.DirectionalLight,{intensity:1.75,castShadow:true,shadowDistance:14}));
 for(const key of ['man','woman']){
  const id='base/models/'+key,dst=ok(og.load.animation(w,id)),e=ok(w.instantiate(ok(og.load.gltf(w,id)),{name:key})),off=key==='man'?-.6:.6;
  ok(w.insert(e,og.Skeleton,{asset:dst.skeleton,rootMotion:'off',rootJoint:ok(og.anim.humanoid(w,{skeleton:dst.skeleton})).bones.find((b:any)=>b.bone==='hips').joint}));ok(w.set(e,og.Transform,{position:{x:side?0:off,y:0,z:side?off*1.4:0}}));
  const bones=ok(og.anim.humanoid(w,{skeleton:dst.skeleton})).bones.slice(0,22);
  const clip=(n:string)=>ok(og.anim.libraryClip(w,{id:'base/anim/100style/everyday#'+n,target:dst.skeleton,footIk:false}));
  if(SOLO){const c=ok(og.anim.libraryClip(w,{id:'base/anim/booca/runs#'+SOLO,target:dst.skeleton,footIk:false}));ok(w.set(e,og.Skeleton,{rootMotion:'planar'}));ok(w.insert(e,og.AnimationPlayer,{clip:c.clip,loop:false,fade:0}));bodies.push({e,key,off,k:1,speed:0,yaw:0,state:'idle',t:0,feet:[],idx:[0],turnFrom:0,fore:0,left:0,was:{x:0,z:0},taps:[]});continue}
  const idle=clip('still'),start=clip('start'),walk=clip(WALK),run=RUN?ok(og.anim.libraryClip(w,{id:'base/anim/booca/runs#'+RUN,target:dst.skeleton,footIk:false})):clip('run'),stop=clip('stop'),turn=clip('turn'),v=(c:any)=>Math.hypot(c.placement.velocity.x,c.placement.velocity.z);
  if(PROBE)console.log('RATE '+JSON.stringify([key,'walk',v(walk),1.4/v(walk),'run',v(run),3.6/v(run),'start',v(start)*start.duration,'bones',bones.map((b:any)=>b.bone)]));
  const is=(param:string,op:string,value:number)=>({param,op,value});
  const asset=ok(og.anim.graph(w,{clips:[idle,start,walk,run,stop,turn],params:['speed','go','stop','turn'],motions:{
   idle:{kind:'clip',clip:idle.name},walk:{kind:'clip',clip:walk.name,speed:1.4/v(walk)},run:{kind:'clip',clip:run.name,speed:3.6/v(run)},start:{kind:'clip',clip:start.name,looping:false},
   stopL:{kind:'clip',clip:stop.name,looping:false,speed:RATE.stop,mirror:true},stopR:{kind:'clip',clip:stop.name,looping:false,speed:RATE.stop},turn:{kind:'clip',clip:turn.name,looping:false,speed:RATE.turn},
   travel:{kind:'blend1d',param:'speed',children:[{motion:'idle',threshold:0},{motion:'walk',threshold:1.4},{motion:'run',threshold:3.6}]},
   launch:{kind:'blend1d',param:'speed',children:[{motion:'start',threshold:v(start)}]},
  },layers:[{name:'base',entry:'idle',states:[{name:'idle',motion:'idle'},{name:'start',motion:'launch',gait:true},{name:'move',motion:'travel',gait:true,sync:'stride'},{name:'stopL',motion:'stopL'},{name:'stopR',motion:'stopR'},{name:'turn',motion:'turn'}],
   transitions:[{from:'idle',to:'turn',conditions:[is('turn','gt',0)],fade:.15},{from:'idle',to:'start',conditions:[is('speed','gt',0)],fade:.12},
    {from:'start',to:'move',exit:1,fade:.1},{from:'turn',to:'move',exit:1,fade:.12},
    ...['start','move'].flatMap(from=>[{from,to:'stopL',conditions:[is('stop','gt',0)],fade:.16},{from,to:'stopR',conditions:[is('stop','lt',0)],fade:.16}]),
    ...['stopL','stopR'].flatMap(from=>[{from,to:'start',conditions:[is('go','gt',0)],fade:.15},{from,to:'idle',exit:1,fade:.3}])]}]} as any));
  ok(w.insert(e,og.AnimationGraph,{asset}));
  const taps:any[]=[];if(LOCK==='0')for(const bone of ['LeftFoot','RightFoot']){const l=ok(w.spawn({parent:e}));ok(w.insert(l,og.FootLock,{skeleton:e,bone,weight:0}));taps.push(l)}
  const feet=['leftFoot','rightFoot'].map(n=>dst.nodes.indexOf(bones.find((b:any)=>b.bone===n).node));
  bodies.push({e,key,off,k:1,speed:0,yaw:0,state:'idle',t:0,feet,idx:bones.map((b:any)=>dst.nodes.indexOf(b.node)),turnFrom:0,fore:0,left:0,was:{x:0,z:0},taps});
 }
 const geom=ok(og.render.boxGeometry(w,{})),mats=[.29,.32].map(v=>ok(og.render.standardMaterial(w,{color:{r:v,g:v+.03,b:v+.06},roughness:.9})));
 for(let i=-7;i<12;i++)for(let j=-7;j<24;j++){const o=ok(w.spawn({position:{x:i,y:-.05,z:j}}));ok(w.set(o,og.Transform,{scale:{x:.993,y:.1,z:.993}}));ok(w.insert(o,og.Mesh,{geometry:geom,material:mats[(i+j+20)%2],receiveShadow:true}))}
 const s=ok(w.resource(og.RenderSettings));s.sky=true;s.shadowCascades=1;s.shadowMapScale=.5;
}});
