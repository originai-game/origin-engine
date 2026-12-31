import {og,defineSystem} from '@origingame/engine';
// LOCK=0: retarget only. LOCK=1: the same clips and graph with the small foot lock. WALK=walk|brisk
const {VIEW='three',PROBE,LOCK='1',WALK='walk',RUN,SOLO,HZ='60',BODIES='man,woman'}=process.env,hz=Number(HZ),keys=BODIES.split(','),side=VIEW==='side';
function ok(r:any){if(!r.ok)throw Error(r.reason);return r.value}
type Body={e:any,key:string,off:number,k:number,speed:number,yaw:number,state:string,t:number,feet:number[],idx:number[],turnFrom:number,fore:number,left:number,was:any,taps:any[]};
const bodies:Body[]=[];let mid={x:0,z:0};
// seconds, commanded speed, commanded heading
const Q=Math.PI/2,PLAN=process.env.PLAN?JSON.parse(process.env.PLAN):process.env.RUNS?[[0,0,0],[1,3.6,0],[4.2,0,0],[5.6,1.4,0],[7.4,3.6,0],[9.4,1.4,0],[10.6,0,0]]:process.env.STEADY?[[0,0,0],[.6,Number(process.env.STEADY),0]]:[[0,0,0],[1.2,1.4,0],[4.4,3.6,0],[6.6,0,0],[8.4,1.4,0],[10.1,0,0],[11.6,1.4,Q],[14.4,1.4,2*Q],[16.2,0,2*Q],[17.8,1.4,Q],[20.4,0,Q]];
const NAMES=['idle','start','move','stopL','stopR','turn','turnR'];
const drive=defineSystem('Drive',{writes:[og.Transform,og.AnimationGraph,og.Skeleton]},(_,time,w)=>{if(SOLO)return;
 const T=time.tick/hz,dt=1/hz,[,go,want]=PLAN.findLast(p=>T>=p[0])!;
 for(const b of bodies){
  const tr=ok(w.get(b.e,og.Transform)),t=ok(og.anim.travel(w,b.e,{heading:og.transform.heading(tr.quaternion),velocity:{x:go*Math.sin(want),y:0,z:go*Math.cos(want)},dt}));
  ok(w.set(b.e,og.Transform,{position:{x:tr.position.x+t.velocity.x*dt,y:0,z:tr.position.z+t.velocity.z*dt},quaternion:og.transform.fromHeading(t.heading)}));
  b.state=NAMES[ok(w.get(b.e,og.AnimationGraph)).state];b.speed=Math.hypot(t.velocity.x,t.velocity.z);
 }
});
const cam=defineSystem('Cam',{phase:'late',reads:[og.Transform,og.AnimationGraph,og.Skeleton,og.FootLock],writes:[og.Camera]},(_,time,w)=>{
 const P=bodies.map(b=>ok(w.get(b.e,og.Transform)).position);mid={x:P.reduce((a,p)=>a+p.x,0)/P.length,z:P.reduce((a,p)=>a+p.z,0)/P.length};
 const c=ok(w.resource(og.Camera));c.position={x:mid.x+(side?6.2:3.7),y:side?1:1.4,z:mid.z+(side?0:4.4)};c.quaternion=og.transform.lookAt(c.position,{x:mid.x,y:.9,z:mid.z});c.fov=30;
 if(PROBE)for(const b of bodies){const p=ok(w.get(b.e,og.Transform)),m=b.idx.map(i=>Array.from(ok(og.anim.getNodeMatrix(w,b.e,i)).elements));console.log('FILM '+JSON.stringify([time.tick/hz,b.key,b.state,p.position.x,p.position.z,Math.atan2(2*p.quaternion.w*p.quaternion.y,1-2*p.quaternion.y**2),m.map(x=>x.slice(12,15)),b.speed,b.taps.map(l=>ok(w.get(l,og.FootLock)).planted)]))}
});
export default og.game({tick:hz,seed:1,systems:[drive,cam],start(w){
 const floor=ok(w.spawn({position:{x:0,y:-.25,z:0}}));ok(w.insert(floor,og.Collider,{shape:'box',size:{x:100,y:.5,z:100}}));
 const sun=ok(w.spawn({quaternion:og.transform.lookAt({x:0,y:0,z:0},{x:-.52,y:-.85,z:-.63})}));ok(w.insert(sun,og.DirectionalLight,{intensity:1.75,castShadow:true,shadowDistance:14}));
 for(const [n,key] of keys.entries()){
  const id='base/models/'+key,dst=ok(og.load.animation(w,id)),e=ok(w.instantiate(ok(og.load.gltf(w,id)),{name:key})),off=1.2*n-.6*(keys.length-1);
  ok(w.insert(e,og.Skeleton,{asset:dst.skeleton}));ok(w.set(e,og.Transform,{position:{x:side?0:off,y:0,z:side?off*1.4:0}}));
  const bones=ok(og.anim.humanoid(w,{skeleton:dst.skeleton})).bones.slice(0,22);
  const clip=(n:string)=>ok(og.anim.libraryClip(w,{id:`base/anim/everyday/${n}`,target:dst.skeleton}));
  const [still,start,walk,stop,turnLeft,turnRight]=['still','start','walk','stop','turnLeft','turnRight'].map(n=>clip('walk#'+n)),run=clip('run#run'),v=(c:any)=>Math.hypot(c.placement.velocity.x,c.placement.velocity.z);
  if(PROBE)console.log('RATE '+JSON.stringify([key,'walk',v(walk),1.4/v(walk),'run',v(run),3.6/v(run),'start',v(start)*start.duration,'bones',bones.map((b:any)=>b.bone)]));
  const asset=ok(og.anim.graph(w,og.anim.stride({still,start,walk,run,stop,turnLeft,turnRight})));
  ok(w.insert(e,og.AnimationGraph,{asset}));
  const taps:any[]=[];if(LOCK==='0')for(const bone of ['leftFoot','rightFoot']){const l=ok(w.spawn({parent:e}));ok(w.insert(l,og.FootLock,{skeleton:e,bone,weight:0}));taps.push(l)}
  const feet=['leftFoot','rightFoot'].map(n=>dst.nodes.indexOf(bones.find((b:any)=>b.bone===n).node));
  bodies.push({e,key,off,k:1,speed:0,yaw:0,state:'idle',t:0,feet,idx:bones.map((b:any)=>dst.nodes.indexOf(b.node)),turnFrom:0,fore:0,left:0,was:{x:0,z:0},taps});
 }
 const geom=ok(og.render.boxGeometry(w,{})),mats=[.29,.32].map(v=>ok(og.render.standardMaterial(w,{color:{r:v,g:v+.03,b:v+.06},roughness:.9})));
 for(let i=-7;i<12;i++)for(let j=-7;j<24;j++){const o=ok(w.spawn({position:{x:i,y:-.05,z:j}}));ok(w.set(o,og.Transform,{scale:{x:.993,y:.1,z:.993}}));ok(w.insert(o,og.Mesh,{geometry:geom,material:mats[(i+j+20)%2],receiveShadow:true}))}
 const s=ok(w.resource(og.RenderSettings));s.sky=true;s.shadowCascades=1;s.shadowMapScale=.5;
}});
