import {og} from '@origingame/engine';
import {broad,views,Tide} from './broad.ts';
function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T { if(!r.ok)throw Error(r.reason); return r.value; }
export default og.game({
  render:{antialias:'msaa4'},
  commands:{...views},systems:[Tide],
  start(w){
    must(og.render.applyQuality(w,'high'));
    Object.assign(must(w.resource(og.DayNight)),{enabled:true,start:9.5,speed:0,azimuth:55});
    broad(w);
    views.shore(w);
  },
});
