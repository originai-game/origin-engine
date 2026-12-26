import {og, type World} from '@origingame/engine';
function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T { if(!r.ok)throw Error(r.reason); return r.value; }
const v=(x:number,y:number,z:number)=>({x,y,z});
function look(w:World,p:ReturnType<typeof v>,t:ReturnType<typeof v>){ Object.assign(must(w.resource(og.Camera)),{position:p,quaternion:og.transform.lookAt(p,t),near:0.05,fov:54}); }
export default og.game({
  commands:{open(w){look(w,v(0,2.5,0),v(0,1.5,-30));},steep(w){look(w,v(0,8,0),v(0,0,-10));},cliff(w){look(w,v(0,2.5,30),v(30,1,24));}},
  start(w){
    must(og.render.applyQuality(w,'high'));
    Object.assign(must(w.resource(og.DayNight)),{enabled:true,start:9.5,speed:0,azimuth:55});
    Object.assign(must(w.resource(og.GlobalIllumination)),{enabled:true});
    const dark=must(og.render.standardMaterial(w,{color:{r:0.2,g:0.18,b:0.15},roughness:0.95}));
    const box=(p:ReturnType<typeof v>,width:number,height:number,depth:number)=>{const e=must(w.spawn({position:p})); must(w.insert(e,og.Mesh,{geometry:must(og.render.boxGeometry(w,{width,height,depth})),material:dark,castShadow:true,receiveShadow:true}));};
    box(v(0,-6,0),400,1,400);
    box(v(40,8,24),10,30,40);
    const sea=must(w.spawn({name:'sea'})); must(w.insert(sea,og.Water,{})); must(w.insert(sea,og.Sea,{endless:true,wind:{x:5,y:1}}));
    look(w,v(0,2.5,0),v(0,1.5,-30));
  },
});
