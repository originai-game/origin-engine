import {og, type World, type SurfacePattern} from '@origingame/engine';
import {valley,views} from './valley.ts';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
const samples: [SurfacePattern,number,number,number,number][]=[
  ['sandstone',0.55,0.26,0.115,0.014],['granite',0.37,0.32,0.29,0.004],['marble',0.78,0.8,0.77,0.002],['wood',0.35,0.14,0.042,0.004],
  ['brick',0.49,0.12,0.052,0.022],['concrete',0.39,0.37,0.33,0.006],['asphalt',0.078,0.076,0.069,0.008],['metal',0.73,0.68,0.58,0.003],
  ['cloth',0.045,0.21,0.27,0.01],['leather',0.29,0.095,0.032,0.008],['snow',0.92,0.96,1,0.023],['ice',0.24,0.55,0.71,0.004],
];
function look(w:World,x:number,y:number,z:number){
  const position=v(x,y,z);
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,v(x,y,0)),near:0.01,fov:36});
}
export default og.game({
  commands:{...views,graphic(w){look(w,8,0,5.35);},detail(w){look(w,-1,0.52,2.22);}},
  start(w){
    must(og.render.applyQuality(w,'low'));
    Object.assign(must(w.resource(og.DayNight)),{enabled:true,start:9.5,speed:0,azimuth:55});
    valley(w);
    look(w,0,0,5.35);
  },
});
