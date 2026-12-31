import {og,defineSystem} from '@origingame/engine';
const {MODE='style',VIEW,PROBE}=process.env,side=VIEW==='side';
const bodies:any[]=[],hz=Number(process.env.HZ||60),first=!!process.env.FIRST;
function ok(r:any){if(!r.ok)throw Error(r.reason);return r.value}
let z=0,x=0,yaw=0,speed=0,last=0;
const ramp=(x:number,n:number)=>Math.max(0,Math.min(1,x/n));
const drive=defineSystem('Drive',{writes:[og.Transform,og.AnimationGraph,og.FootLock]},(_,t,w)=>{
 const f=t.tick*60/hz-30; const target=process.env.EDGE?(f<=36?0:f<96?3.6:f<151?1.4:f<155?0:f<240?1.4:f<=320?0:1.4*ramp(f-320,24)):1.4*ramp(f-36,24)+2.2*ramp(f-165,30)-3.6*ramp(f-265,30)+1.4*ramp(f-340,24)-1.4*ramp(f-430,24);speed=process.env.ACC?og.anim.gaitSpeed(speed,{x:0,y:0,z:target},1/hz,Number(process.env.ACC),1):target;yaw=Math.PI/2*ramp(f-(process.env.EDGE?326:480),45);if(process.env.FILM){const T=t.tick/hz,plan:number[][]=[[0,0],[.8,1.4],[3.4,3.6],[5.4,0],[6.6,3.6],[7.7,0],[7.77,1.4],[9.6,0],[11.6,1.4],[14.5,0]];speed=T<=1/hz?0:og.anim.gaitSpeed(last,{x:0,y:0,z:plan.findLast(p=>T>=p[0])![1]},1/hz);yaw=Math.PI/2*ramp(T-10.4,.75)+Math.PI/2*ramp(T-12.4,.9);last=speed}z+=speed*Math.cos(yaw)/hz;x+=speed*Math.sin(yaw)/hz;
 for(const {e,offset,locks} of bodies){ok(w.set(e,og.Transform,{position:{x:x+(side?0:offset),y:0,z:z+(side?offset:0)},quaternion:og.transform.fromHeading(yaw)}));ok(og.anim.setParams(w,e,{speed}));}
});
const log=defineSystem('Read',{phase:'late',reads:[og.Transform,og.AnimationGraph,og.Skeleton,og.FootLock],writes:[og.Camera]},(_,t,w)=>{
 const c=ok(w.resource(og.Camera)); c.position={x:x+(side?5:VIEW==='three'?3.2:0),y:VIEW==='three'?1.35:1.01,z:z+(side?0:VIEW==='three'?3.8:5)};c.quaternion=og.transform.lookAt(c.position,{x,y:.935,z});c.fov=side?31:26;
 if(PROBE)for(const {e,key,indices,locks} of bodies){const p=ok(w.get(e,og.Transform)).position;const matrices=indices.map((i:number)=>Array.from(ok(og.anim.getNodeMatrix(w,e,i)).elements));console.log('POSE '+JSON.stringify([t.tick*60/hz-30,key,p.z,matrices.map(m=>m.slice(12,15)),locks.map(l=>ok(w.get(l,og.FootLock)).locked)]));const g=ok(w.get(e,og.AnimationGraph));console.log('STATE '+JSON.stringify([t.tick*60/hz-30,key,g.state,g.stateTime,speed]));console.log('SOLE '+JSON.stringify([t.tick*60/hz-30,key,p.z,matrices.slice(14),locks.map(l=>ok(w.get(l,og.FootLock)).locked),p.x,yaw]))}
});
export default og.game({tick:hz,seed:1,systems:[drive,log],start(w){
 const floor=ok(w.spawn({position:{x:0,y:-.25,z:0}}));ok(w.insert(floor,og.Collider,{shape:'box',size:{x:100,y:.5,z:100}}));
 const sun=ok(w.spawn({quaternion:og.transform.lookAt({x:0,y:0,z:0},{x:-.52,y:-.85,z:-.63})}));ok(w.insert(sun,og.DirectionalLight,{intensity:1.75,castShadow:true,shadowDistance:14}));
 for(const key of ['man','woman']){
  const id='base/models/'+key,dst=ok(og.load.animation(w,id)),e=ok(w.instantiate(ok(og.load.gltf(w,id)),{name:key}));ok(w.insert(e,og.Skeleton,{asset:dst.skeleton,rootMotion:'off'}));
  const map=ok(og.anim.humanoid(w,{skeleton:dst.skeleton})),bones=map.bones.slice(0,22);console.log('BONES '+JSON.stringify(bones.map(b=>[b.bone,b.node,b.restPosition])));
  const names=MODE==='style'?['100style/everyday#still','100style/everyday#walk','100style/everyday#run']:MODE==='ual'?['ual#Idle_Loop','ual#Walk_Loop','ual#Jog_Fwd_Loop']:['100style/everyday#still',MODE==='jog'?'booca#la_traben':'race#la_gehen','booca#la_lauf'];
  const clips=names.map(n=>ok(og.anim.libraryClip(w,{id:'base/anim/'+n,target:dst.skeleton,footIk:!process.env.NOIK})));
  const motions:any={},children=clips.map((c,i)=>{const threshold=[0,1.4,3.6][i];const v=c.placement?.velocity;const native=v?Math.hypot(v.x,v.z):(key==='man'?[0,1.052,6.261]:[0,.900,5.372])[i];
   const speed=i&&!process.env.RAW?threshold/native:1;console.log('RATE '+JSON.stringify([key,c.name,c.duration,native,speed]));motions[c.name]={kind:'clip',clip:c.name,speed};return {motion:c.name,threshold}});
  motions.travel={kind:'blend1d',param:'speed',children};const layer:any={name:'base',entry:'move',states:[{name:'move',motion:'travel',sync:'stride',gait:true}]};
  if(first){const c=ok(og.anim.libraryClip(w,{id:'base/anim/100style/everyday#first',target:dst.skeleton,footIk:true}));clips.push(c);motions.first={kind:'clip',clip:'first',looping:false};layer.entry='rest';layer.states.push({name:'rest',motion:'still'},{name:'launch',motion:'first',duration:.317});layer.transitions=[{from:'rest',to:'launch',conditions:[{param:'speed',op:'gt',value:.001}],fade:.04},{from:'launch',to:'move',exit:.97,fade:.017},{from:'move',to:'rest',conditions:[{param:'speed',op:'lt',value:.001}],fade:.18}]}
  const desc=process.env.STRIDE?og.anim.stride(clips[0],ok(og.anim.libraryClip(w,{id:'base/anim/100style/everyday#first',target:dst.skeleton,footIk:true})),clips[1],clips[2]):{clips,params:['speed'],motions,layers:[layer]};
  if(process.env.FADE){const tr=desc.layers[0].transitions;tr.unshift({from:'idle',to:'move',conditions:[{param:'speed',op:'gt',value:2}],fade:Number(process.env.FADE)});if(process.env.STOP)tr.at(-1).inertialize=true;}
  if(process.env.EARLY)desc.layers[0].transitions.unshift({from:'first',to:'move',conditions:[{param:'speed',op:'gt',value:Number(process.env.EARLY)}],fade:Number(process.env.BLEND||.15)});
  const asset=ok(og.anim.graph(w,desc));ok(w.insert(e,og.AnimationGraph,{asset}));
  const locks=(process.env.AUTO||process.env.FILM?[]:['LeftFoot','RightFoot']).map(bone=>{const l=ok(w.spawn({parent:e}));ok(w.insert(l,og.FootLock,{skeleton:e,bone,groundReach:.35,pelvisDrop:.06,maxPlantSpeed:1.4,maxDistance:.55,release:.2,weight:process.env.RAW?0:1}));return l});
  bodies.push({e,key,locks,indices:bones.map(b=>dst.nodes.indexOf(b.node)),offset:(key==='man'?-1:1)*(side?-.79:.56)});
 }
 const geom=ok(og.render.boxGeometry(w,{}));const mats=[.29,.32].map(v=>ok(og.render.standardMaterial(w,{color:{r:v,g:v+.03,b:v+.06},roughness:.9})));
 for(let i=-6;i<6;i++)for(let j=-6;j<24;j++){let o=ok(w.spawn({position:{x:i,y:-.05,z:j}}));ok(w.set(o,og.Transform,{scale:{x:.993,y:.1,z:.993}}));ok(w.insert(o,og.Mesh,{geometry:geom,material:mats[(i+j+20)%2],receiveShadow:true}))}
 const settings=ok(w.resource(og.RenderSettings));settings.sky=true;settings.shadowCascades=1;settings.shadowMapScale=.5;
}});
