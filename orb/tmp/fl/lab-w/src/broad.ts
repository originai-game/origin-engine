import {og,type World,type SurfacePattern} from '@origingame/engine';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
const pos=(x:number,y:number,z:number)=>v(x+120,y,z);
function shot(w:World,position:ReturnType<typeof v>,target:ReturnType<typeof v>,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,target),near:0.025,fov});
}
let line:{x:number,y:number,z:number}[]=[];
// Along the longest river's course: `from`..`to` its length's shares, the eye `up` over the water and `side` off it (m).
function along(w:World,from:number,side:number,up:number,to:number,aim:number,fov:number,down=0){
  const at=(s:number)=>line[Math.round(s*(line.length-1))];
  const a=at(from),b=at(to),n=line[Math.min(Math.round(from*(line.length-1))+1,line.length-1)],m=line[Math.max(Math.round(from*(line.length-1))-1,0)];
  const dx=n.x-m.x,dz=n.z-m.z,l=Math.hypot(dx,dz)||1,q=v(-dz/l,0,dx/l);
  shot(w,v(a.x+q.x*side,a.y+up,a.z+q.z*side),v(b.x+q.x*aim,b.y-down,b.z+q.z*aim),fov);
}
export const views={
  reach(w:World){along(w,0.35,-5.5,1.7,0.6,0,56);},
  bank(w:World){along(w,0.5,-2,1.5,0.54,-6,46);},
  over(w:World){along(w,0.45,0,16,0.46,0,54);},
  mouth(w:World){along(w,0.8,0,20,0.93,0,60);},
  source(w:World){along(w,0.03,1,14,0.0,0,54);},
};
export function broad(w:World){
  const columns=257,rows=257,size={x:128,y:128};
  const detail=must(og.procgen.heightmap({columns,rows,size,seed:11,noise:{frequency:6,octaves:6,maxHeight:1}}));
  const heights=detail.heights.map((h,i)=>{
    const x=i%columns/2-64,z=Math.floor(i/columns)/2-64;
    const side=Math.abs(x-9*Math.sin(z*0.045));
    return 3-z*0.004+Math.max(0,side-3)*0.045+Math.max(0,side-13)*0.16+h*(0.1+Math.min(side*0.03,1.2));
  });
  const basin=must(og.procgen.basin({columns,rows,size,seed:11,stages:[
    {kind:'water',source:3000,minLength:40,width:9,depth:1.1,rock:0},
    {kind:'materials',rules:[
      {layer:0,bands:[{input:'slope',min:34,fade:16,breakup:12}]},
      {layer:1,bands:[{input:'water',max:1.2,fade:1.3,breakup:0.5}]},
      {layer:2,bands:[{input:'slope',max:30,fade:19},{input:'water',min:1,fade:0.8}]},
    ]},
  ]},heights));
  const {heights:carved,control}=basin.terrain;
  function surface(pattern:SurfacePattern,r:number,g:number,b:number,seed:number,relief:number,moisture=0,alphaTest=0){
    const maps=must(og.procgen.surface({pattern,side:512,seed,relief,moisture,size:{x:1,y:1},weathering:0.66,color:{r,g,b}}));
    // Vary the threshold only at the thinning rim. Full-density shoots and mat stay opaque.
    if(alphaTest)for(let i=3;i<maps.albedo.length;i+=4)maps.albedo[i]=Math.min(255,52+maps.albedo[i]);
    if(pattern==='stone'||pattern==='granite')for(let i=1;i<maps.orm.length;i+=4)
      maps.orm[i]=Math.max(maps.orm[i],Math.round(255*(0.87-0.72*moisture)));
    const image=(key:'albedo'|'normal'|'orm')=>must(og.load.imagePixels(w,`pass/${seed}/${moisture}/${key}`,{width:maps.side,height:maps.side,kind:key==='albedo'?'color':'linear',rgba:maps[key]})).texture;
    const albedo=image('albedo'),normal=image('normal'),orm=image('orm');
    const material=must(og.render.standardMaterial(w,{map:albedo,normalMap:normal,roughness:1,metalness:1,roughnessMap:orm,metalnessMap:orm,aoMap:orm,alphaTest}));
    return {material,layer:{albedo,normal,tile:1,roughness:pattern==='stone'?0.95:0.84,displacement:relief}};
  }
  const rivers=basin.water.rivers;
  const longest=rivers.reduce((a,b)=>b.stations.length>a.stations.length?b:a).stations;
  const each=Math.abs(longest[8]-longest[0])<3?8:9;
  line=Array.from({length:longest.length/each},(_,i)=>v(longest[each*i]-64,longest[each*i+1],longest[each*i+2]-64));
  const rock=surface('stone',0.104,0.095,0.079,541,0.012),soil=surface('soil',0.091,0.109,0.041,431,0.025),gravel=surface('alluvium',0.135,0.12,0.101,733,0.018,0.23);
  const {data,geometry:field}=must(og.terrain.create(w,{columns,rows,size,heights:carved,control,water:basin.water,cliffs:basin.cliffs,collision:true,layers:[rock.layer,gravel.layer,soil.layer]}));
  const ground=must(w.spawn({}));
  must(w.insert(ground,og.Collider,{shape:'heightfield',mesh:field}));
  must(w.insert(ground,og.Terrain,{data,exposeSoil:true}));
  must(w.insert(ground,og.CoverBlades,{height:0.17,width:0.003,density:460,dryness:0.58}));
  const water=must(w.spawn({}));
  must(w.insert(water,og.Water,{foamAmount:0.65}));
  must(w.insert(water,og.TerrainWater,{terrain:ground,riverMedium:'river'}));
}
