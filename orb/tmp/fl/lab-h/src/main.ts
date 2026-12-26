import {og,defineSystem,vec3,type World} from '@origingame/engine';
function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T { if(!r.ok)throw Error(r.reason); return r.value; }
const v=(x:number,y:number,z:number)=>({x,y,z});
// The harbour's rescue boat (showcase/storm-harbour lib/hull.ts), and the same lines for a dinghy and a ship.
const ST=[[-6.6,1.85,1.55,-0.55,0.1,1.1],[-3,2.05,1.5,-0.95,-0.2,1.1],[0,2.15,1.75,-0.95,-0.2,1.1],[3,2.05,1.35,-0.87,-0.2,1.2],[5,1.75,0.8,-0.45,0.2,1.35],[6.2,1.25,0.3,0.15,0.6,1.5],[7,0.5,0.1,0.9,1.1,1.6]];
const HULLS=[
  {name:'dinghy',l:0.3,b:0.4,h:0.45,mass:420,speed:7,x:-300,color:{r:0.8,g:0.35,b:0.06}},
  {name:'boat',l:1,b:1,h:1,mass:18500,speed:11,x:0,color:{r:0.8,g:0.16,b:0.05}},
  {name:'ship',l:6,b:3.4,h:4,mass:18500*6*3.4*4,speed:9,x:400,color:{r:0.1,g:0.16,b:0.24}},
];
const ring=[0,1,3,4,2];
const idx:number[]=[];
for(let s=0;s+1<ST.length;s++)for(let i=0;i<5;i++){const a=s*5+ring[i]!,b=s*5+ring[(i+1)%5]!;idx.push(a,b,b+5,a,b+5,a+5);}
const last=(ST.length-1)*5;for(let i=1;i<4;i++)idx.push(ring[0]!,ring[i+1]!,ring[i]!,last+ring[0]!,last+ring[i]!,last+ring[i+1]!);
let SEA:any,ships:any[]=[],view=1,drop=false,open=0,cam={y:0,on:false};
const Run=defineSystem('LabRun',{reads:[og.Sea,og.Water,og.Buoyancy,og.RigidBody,og.Collider,og.Wind],writes:[og.Transform,og.Velocity,og.Camera]},(_q,time,world)=>{
  const w=world as any as World;
  if(time.dt===0)return;
  HULLS.forEach((k,i)=>{
    const e=ships[i],t=must(w.get(e,og.Transform)),u=must(w.get(e,og.Velocity));
    const ahead=vec3.applyQuaternion(v(0,0,1),t.quaternion),speed=vec3.dot(u.linear,ahead);
    const wet=must(w.get(e,og.Buoyancy)).submerged>0.02?1:0;
    must(og.physics.applyForce(w,e,vec3.scale(v(ahead.x,0,ahead.z),k.mass*Math.max(-1,Math.min(k.l<1?3:8,(k.speed-speed)*3))*wet)));
    // A hand on the helm: back to +z.
    must(og.physics.applyTorque(w,e,v(0,k.mass*k.l*k.l*30*(-Math.atan2(ahead.x,ahead.z)*2-u.angular.y*2),0)));
  });
  if(open){const h=og.physics.waterHeight(w,SEA,150,0),y=Math.max(3.2,(h.ok?h.value:0)+2);const eye=v(150,y,0),t=open===1?v(140,y-1.4,-24):v(174,y-1.4,6);Object.assign(must(w.resource(og.Camera)),{position:eye,quaternion:og.transform.lookAt(eye,t),near:0.1,fov:54});return;}
  if(drop)return;
  const k=HULLS[view]!,t=must(w.get(ships[view],og.Transform)),s=Math.max(k.l,0.42);
  if(!cam.on){cam.y=t.position.y;cam.on=true;}
  cam.y+=(t.position.y-cam.y)*Math.min(1,2.2*time.dt);
  const eye=v(t.position.x-5.5*s,cam.y+(view===2?14:2.7),t.position.z-16*s);
  const h=og.physics.waterHeight(w,SEA,eye.x,eye.z);if(h.ok)eye.y=Math.max(eye.y,h.value+1.1);
  const target=v(t.position.x,cam.y*0.5+t.position.y*0.5+(view===2?2:0.4),t.position.z+2*s);
  Object.assign(must(w.resource(og.Camera)),{position:eye,quaternion:og.transform.lookAt(eye,target),near:0.1,fov:54});
});
const pick=(i:number)=>()=>{view=i;drop=false;cam.on=false;};
function fall(w:World){
  drop=true;
  const eye=v(150,5,-9),t=v(150,0,3);
  Object.assign(must(w.resource(og.Camera)),{position:eye,quaternion:og.transform.lookAt(eye,t),near:0.1,fov:54});
  const mat=must(og.render.standardMaterial(w,{color:{r:0.7,g:0.4,b:0.15},roughness:0.7}));
  const box=must(w.spawn({position:v(147,9,3)}));must(w.insert(box,og.Mesh,{castShadow:true,geometry:must(og.render.boxGeometry(w,{width:1.5,height:1.5,depth:1.5})),material:mat}));
  must(w.insert(box,og.RigidBody,{kind:'dynamic',mass:1900}));must(w.insert(box,og.Collider,{shape:'box',size:v(1.5,1.5,1.5)}));must(w.insert(box,og.Buoyancy,{waterDensity:1025}));
  const ball=must(w.spawn({position:v(153,9,3)}));must(w.insert(ball,og.Mesh,{castShadow:true,geometry:must(og.render.sphereGeometry(w,{radius:1})),material:mat}));
  must(w.insert(ball,og.RigidBody,{kind:'dynamic',mass:2200}));must(w.insert(ball,og.Collider,{shape:'sphere',radius:1}));must(w.insert(ball,og.Buoyancy,{waterDensity:1025}));
}
export default og.game({
  commands:{
    down(){open=1;},across(){open=2;},
    gale(w:World){must(w.set(SEA,og.Sea,{wind:{x:5.3,y:-18.2}}));},
    dinghy:pick(0),boat:pick(1),ship:pick(2),fall,
    swell(w:World){must(w.set(SEA,og.Sea,{swellHeight:7,swellPeriod:11}));},
    flat(w:World){must(w.set(SEA,og.Sea,{swellHeight:0}));},
  },
  systems:[Run],
  start(w){
    must(og.render.applyQuality(w,'high'));
    Object.assign(must(w.resource(og.DayNight)),{enabled:true,start:9.5,speed:0,azimuth:200});
    Object.assign(must(w.resource(og.Wind)),{direction:v(0.28,0,-0.96),speed:5});
    const sea=must(w.spawn({position:v(0,0,0)}));SEA=sea;
    must(w.insert(sea,og.Water,{medium:'coastal',depth:60}));
    must(w.insert(sea,og.Sea,{fetch:60000,swellHeight:0,swellPeriod:11,swellDirection:{x:0.05,y:-1},choppiness:0.85}));
    ships=HULLS.map(k=>{
      const positions=new Float32Array(ST.flatMap(([z,g,c,ke,cy,t])=>[0,ke!*k.h,z!*k.l, c!*k.b,cy!*k.h,z!*k.l, -c!*k.b,cy!*k.h,z!*k.l, g!*k.b,t!*k.h,z!*k.l, -g!*k.b,t!*k.h,z!*k.l]));
      const mesh=must(og.render.bufferGeometry(w,{positions,indices:new Uint32Array(idx),crease:0.5,physics:true}));
      const e=must(w.spawn({position:v(k.x,0,0)}));
      must(w.insert(e,og.Mesh,{castShadow:true,geometry:mesh,material:must(og.render.standardMaterial(w,{color:k.color,roughness:0.5}))}));
      must(w.insert(e,og.RigidBody,{kind:'dynamic',mass:k.mass,centerOfMass:v(0,(k.l<1?-0.8:-0.45)*k.h,-0.9*k.l),canSleep:false}));
      must(w.insert(e,og.Collider,{shape:'convex',mesh}));
      must(w.insert(e,og.Buoyancy,{waterDensity:1025,samples:9,drag:7,dragAxes:v(1,1,0.02),angularDrag:0}));
      must(w.insert(e,og.Velocity,{}));
      return e;
    });
  },
});
