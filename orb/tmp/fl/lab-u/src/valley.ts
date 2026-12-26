import {og,type World,type Geometry,type Material,type SurfacePattern,type PlantImage} from '@origingame/engine';
import {bankRoots} from './bank.ts';

function must<T>(r:{ok:true;value:T}|{ok:false;reason:string}):T {
  if(!r.ok)throw Error(r.reason);
  return r.value;
}
const v=(x:number,y:number,z:number)=>({x,y,z});
const pos=(x:number,y:number,z:number)=>v(x+120,y,z);
function shot(w:World,position:ReturnType<typeof v>,target:ReturnType<typeof v>,fov:number){
  Object.assign(must(w.resource(og.Camera)),{position,quaternion:og.transform.lookAt(position,target),near:0.025,fov});
}
const mix=(a:number,b:number,t:number)=>a+(b-a)*t;
const moves=Object.fromEntries(Array.from({length:120},(_,k)=>[`m${k}`,(w:World)=>{
  const s=k/119,t=s*s*(3-2*s);
  shot(w,pos(mix(0.6,0,t)+0.9*Math.sin(Math.PI*t),mix(2.55,4.6,t),mix(1.5,-2.45,t)),pos(mix(-0.4,1.57,t),mix(3.8,5.35,t),-6),mix(54,48,t));
}]));
// Down through the pool's surface, on under it towards the fall's foot, a look up, and out again: [s, x, y over the water, z, target x, target y over the water, target z].
const KEYS=[[0,0.3,0.32,-1.7,-0.5,0.15,-5.2],[1.2,0.1,0.07,-2.1,-0.5,0,-5.2],[2.4,0,-0.07,-2.4,-0.5,-0.1,-5.2],[3.4,-0.1,-0.26,-2.9,-0.5,-0.2,-5.2],[4.6,-0.2,-0.3,-3.5,-0.5,0.1,-5.2],[5.6,-0.2,-0.3,-3.6,-0.4,0.9,-4.4],[6.4,-0.1,-0.05,-3.2,-0.4,0.3,-5.2],[7,0.1,0.2,-2.8,-0.5,0.2,-5.2]];
const dive=Object.fromEntries(Array.from({length:211},(_,k)=>[`d${k}`,(w:World)=>{
  const t=k/30;let i=0;while(i<KEYS.length-2&&KEYS[i+1][0]<=t)i++;
  const a=KEYS[i],b=KEYS[i+1],q=(t-a[0])/(b[0]-a[0]),m=a.map((_,n)=>{
    const p=KEYS[Math.max(i-1,0)][n],c=KEYS[Math.min(i+2,KEYS.length-1)][n],h=b[0]-a[0];
    const s0=(b[n]-p)/(b[0]-KEYS[Math.max(i-1,0)][0]||1)*h,s1=(c-a[n])/(KEYS[Math.min(i+2,KEYS.length-1)][0]-a[0]||1)*h;
    return (2*q**3-3*q*q+1)*a[n]+(q**3-2*q*q+q)*s0+(3*q*q-2*q**3)*b[n]+(q**3-q*q)*s1;});
  const over=(x:number,z:number)=>{const r=og.physics.water(w,pos(x,0.4,z));return r.ok&&r.value?r.value.height:NaN;};
  const y=over(0.1,-2.6);
  if(k%30===0)console.log(`dive ${k} level ${y} at the camera ${over(m[1],m[3])} breaking ${JSON.stringify(og.physics.breakingWater?.(w,pos(-0.5,y,-5.2),4))}`);
  shot(w,pos(m[1],y+m[2],m[3]),pos(m[4],y+m[5],m[6]),62);
}]));
export const views={
  ...dive,
  ...moves,
  pass(w:World){shot(w,pos(-1,2.1,15),pos(-0.5,3.95,1),48);},
  falls(w:World){shot(w,pos(0.6,2.55,1.5),pos(-0.4,3.8,-6),54);},
  pool(w:World){shot(w,pos(0.35,1.64,-1.4),pos(-1.4,1.26,-5.1),54);},
  ledge(w:World){shot(w,pos(0,4.6,-2.45),pos(1.57,5.35,-5.85),48);},
  shoal(w:World){shot(w,pos(-0.4,1.78,2.4),pos(0.73,0.91,-0.52),51);},
  leaf(w:World){shot(w,pos(-2.15,2.65,-1.48),pos(-2.61,2.31,-2.2),13);},
  flower(w:World){shot(w,pos(-2.13,1.99,-2.81),pos(-2.25,1.78,-3),37);},
  pebbles(w:World){shot(w,pos(1.53,1.64,-0.16),pos(1.81,1.14,-0.5),39);},
  stone(w:World){shot(w,pos(0.1,7.5,-9.1),pos(1.14,6.2,-7.03),40);},
  head(w:World){shot(w,pos(-0.25,10.6,-8.6),pos(-0.25,6.5,-8.3),52);},
  headside(w:World){shot(w,pos(-2.4,8.3,-10.4),pos(0.1,6.5,-8),50);},
  brink(w:World){shot(w,pos(-0.2,8.3,-2.9),pos(-0.4,6.0,-6.6),50);},
  upper(w:World){shot(w,pos(0.7,8.1,-9.2),pos(-0.4,6.1,-5.9),55);},
  mill(w:World){shot(w,pos(5.8,2.95,9.5),pos(4.7,2.7,7),38);},
  fleece(w:World){shot(w,pos(4.6,2.2,8),pos(4.6,2.25,7.36),35);},
};
const env:Record<string,string|undefined>=(globalThis as any).process?.env??{};
export function valley(w:World){
  const columns=257,rows=257,size={x:64,y:64};
  const detail=must(og.procgen.heightmap({columns,rows,size,seed:32,noise:{frequency:7,octaves:7,maxHeight:2}}));
  const heights=detail.heights.map((h,i)=>{
    const x=i%columns/4-32,z=Math.floor(i/columns)/4-32;
    const side=Math.abs(x-0.5*Math.sin(z*0.28));
    const slope=Math.max(0,side-6);
    const ledge=z+6+Math.min(1,side/4)*(Math.sin(x*1.5)*1.15+3*(h-1));
    return 0.9-z*0.045+Math.min(1.06,side*0.33)+slope*(0.4+h*0.53)+(ledge<0?5.5:0)+h*0.15;
  });
  const basin=must(og.procgen.basin({columns,rows,size,seed:32,stages:[
    {kind:'thermal',iterations:2,strata:{thickness:0.8,dip:7}},
    {kind:'water',source:950,minLength:6,width:2.1,depth:0.68,rock:0},
    {kind:'cliffs',height:1.5,slope:50,step:0.4,bed:0.77,joint:1.2,relief:0.55},
    {kind:'materials',rules:[
      {layer:0,bands:[{input:'slope',min:34,fade:16,breakup:12}]},
      {layer:1,bands:[{input:'water',max:0.55,fade:1.3,breakup:0.5}]},
      {layer:2,bands:[{input:'slope',max:30,fade:19},{input:'height',max:8,fade:1.6},{input:'water',min:0.4,fade:0.35}]},
      {layer:3,bands:[{input:'height',min:9.2,fade:1.7,breakup:1.3},{input:'slope',max:32,fade:17}]},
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
  const rock=surface('stone',0.104,0.095,0.079,541,0.012),worn=surface('granite',0.144,0.142,0.138,712,0.004);
  const moss=surface('soil',0.091,0.109,0.041,431,0.025),snow=surface('snow',0.88,0.92,1,249,0.014);
  function mesh(geometry:Geometry,material:Material,position:ReturnType<typeof v>){
    const e=must(w.spawn({position}));
    must(w.insert(e,og.Mesh,{geometry,material,castShadow:true,receiveShadow:true}));
  }
  const moisture=carved.map((_,i)=>Math.max(control![4*i+2]/510,1-(basin.shore?.[i]??10)/3));
  for(const {stations:s,falls} of basin.water.rivers){
    const n=Math.abs(s[8]-s[0])<1.5?8:9;
    const points=Array.from({length:s.length/n},(_,i)=>pos(s[n*i]-32,s[n*i+1],s[n*i+2]-32));
    for(const index of falls){
      const p=points[index+1],drop=points[index].y-p.y;
      const cloud=must(w.spawn({position:p}));
      must(w.insert(cloud,og.Volume,{radius:drop*0.075,fade:drop*0.22}));
      must(w.insert(cloud,og.FogVolume,{density:0.032,scattering:0.91}));
      for(let i=0;i<moisture.length;i++){
        const x=i%columns/4+88-p.x,z=Math.floor(i/columns)/4-32-p.z;
        const distance=Math.hypot(x,z,(carved[i]-p.y)*0.55);
        moisture[i]=Math.max(moisture[i],1-distance/(drop*1.4));
      }
    }
  }
  const river=must(og.procgen.riverbed({columns,size,heights:carved,cliffs:basin.cliffs,rivers:basin.water.rivers,seepage:moisture,seed:513,gravelVariants:12,gravelSpacing:0.037,dryingAzimuth:145}));
  const {heights:bed,inundation,boulders,moss:skin,mossColors,gravel,placement:habitat}=river;
  // Rooting habitat survives a thin deposit of fines. Sample it before reweighting the visible bed.
  const coverPixels=new Uint8Array(bed.length*4);
  const roots=new Float32Array(bed.length);
  for(const [i,flood] of inundation.entries()){
    const distance=basin.shore?.[i]??10;
    const bank=Math.max(0,Math.min(1,(3.25-distance)/1.35));
    const density=flood>=0.9?0:control![4*i+2]*(1-flood);
    const sediment=control![4*i+1]/255;
    roots[i]=bank*Math.min(1,density/255+0.84*sediment*(1-flood));
    coverPixels[4*i]=Math.round((1-bank)*density);
    coverPixels[4*i+3]=255;
  }
  const densityMap=must(og.load.imagePixels(w,'bank/roots',{width:columns,height:rows,kind:'linear',rgba:coverPixels})).texture;
  if(control&&basin.shore)for(const [i,distance] of basin.shore.entries()){
    const drift=Math.round(control[i*4+2]*Math.max(0,Math.min(1,(1.75-distance)/0.85)));
    control[i*4+1]+=drift;
    control[i*4+2]-=drift;
  }
  const gravelBed=surface('alluvium',0.135,0.12,0.101,733,0.018,0.23);
  const {data,geometry:field}=must(og.terrain.create(w,{columns,rows,size,heights:bed,control,water:basin.water,cliffs:[...(env.WNOCLIFF?[]:basin.cliffs),...(env.WNOBOULD?[]:boulders)],collision:true,layers:[rock.layer,gravelBed.layer,moss.layer,snow.layer]}));
  const ground=must(w.spawn({position:pos(0,0,0)}));
  must(w.insert(ground,og.Collider,{shape:'heightfield',mesh:field}));
  must(w.insert(ground,og.Terrain,{data,exposeSoil:true,lodSpacing:0.01,lodRing:256}));
  must(w.insert(ground,og.GroundCover,{data,layers:0,densityMap,patchSize:0.47,patchThreshold:0.48}));
  must(w.insert(ground,og.CoverBlades,{height:0.17,width:0.003,density:460,dryness:0.58}));
  const water=must(w.spawn({}));
  must(w.insert(water,og.Water,{foamAmount:0.65}));
  if(!(globalThis as any).process?.env?.WDRY)must(w.insert(water,og.TerrainWater,{terrain:ground,riverMedium:(globalThis as any).process?.env?.WMED||'glacial'}));
  const variants=7;
  const outcrop=must(og.procgen.outcrop({columns,heights:bed,seepage:moisture,spacing:{x:0.25,y:0.25},variants,seed:35,slope:39,bed:0.68,joint:1.36}));
  const blocks=must(og.terrain.createInstances(w,outcrop.instances));
  const wet=surface('stone',0.12,0.115,0.095,434,0.009,0.63).material;
  for(let i=0;i<((globalThis as any).process?.env?.WNOROCK?0:variants);i++){
    const geometry=must(og.render.rockGeometry(w,{size:v(1,1,1),seed:37+i*712,facets:18,anisotropy:0.27,dip:0.11,ledges:3,chips:19,chipSize:0.25,relief:0.048,detail:3,crease:0.46}));
    for(const kind of [i,i+variants]){
      const e=must(w.spawn({name:`bedrock-${kind}`,position:pos(-32,0,-32)}));
      must(w.insert(e,og.GroundCover,{instances:blocks,kind,colorVariation:0.37}));
      must(w.insert(e,og.CoverMesh,{geometry,material:kind>=variants?wet:i%3?rock.material:worn.material}));
    }
  }
  const cover=Array.from({length:9},(_,i)=>({kind:i,...(i?{variantOf:0}:{}),shape:'gravel' as const,prototype:true,size:0.49,seed:271+i,dry:0}));
  const debris=must(og.procgen.landscape({terrain:{columns,rows,size,seed:723,stages:[{kind:'materials',rules:[
    {layer:0,bands:[{input:'slope',min:36}]},{layer:1,bands:[{input:'slope',max:36}]},
  ]}]},weathering:0.92,cover,
    layers:[{kind:0,seed:124,radius:0.31,minScale:0.09,maxScale:1.12,scaleSkew:2,align:0.78,sink:0.09,clusterScale:1.85,clusterThreshold:0.41,density:[{field:2,min:0.9,max:1}]}]},bed));
  const stones=must(og.terrain.createInstances(w,debris.placement.instances));
  for(const [kind,m] of debris.cover.entries()){
    if(!m.indices.length)continue;
    const e=must(w.spawn({name:`gravel-${kind}`,position:pos(-32,0,-32)}));
    must(w.insert(e,og.GroundCover,{instances:stones,kind,colorVariation:0.44}));
    must(w.insert(e,og.CoverMesh,{geometry:must(og.render.bufferGeometry(w,{...m,physics:false})),material:kind%3?rock.material:worn.material}));
  }
  const sitesOnBank=bankRoots(river,roots,debris.placement.instances,columns);
  const grass=must(og.render.standardMaterial(w,{side:'double',roughness:0.89,foliage:{translucency:0.28}}));
  for(let i=0;i<sitesOnBank.length;i+=8192*4){
    const tuft=must(og.procgen.grassTufts({sites:sitesOnBank.subarray(i,i+8192*4),seed:145+i,dry:0.34}));
    mesh(must(og.render.bufferGeometry(w,{...tuft,physics:false})),grass,pos(-32,0,-32));
  }
  const deposits=new DataView(habitat.instances.buffer,habitat.instances.byteOffset,habitat.instances.byteLength);
  const stride=gravel.length+3;
  for(let i=0;i<deposits.byteLength;i+=32){
    const kind=deposits.getUint16(i+26,true);
    if(kind===3)continue;
    const wetness=deposits.getUint32(i+28,true)/255;
    deposits.setUint16(i+26,kind+stride*Math.round(3*wetness),true);
  }
  const bank=must(og.terrain.createInstances(w,habitat.instances));
  const cushion=surface('moss',0.034,0.052,0.019,849,0.009,0.14,0.055).material;
  if(skin.indices.length)mesh(must(og.render.bufferGeometry(w,{...skin,colors:mossColors,physics:false})),cushion,pos(-32,0,-32));
  const finishes=[[rock.material,worn.material],...[0.18,0.36,0.54].map(m=>[
    surface('stone',0.104,0.095,0.079,541,0.012,m).material,
    surface('granite',0.144,0.142,0.138,712,0.004,m).material,
  ])];
  for(const [i,{positions,indices,uvs}] of gravel.entries()){
    const geometry=must(og.render.bufferGeometry(w,{positions,indices,uvs,physics:false}));
    for(const [band,materials] of finishes.entries()){
      const kind=(i===0?0:i+3)+band*stride;
      const e=must(w.spawn({name:`river-${kind}`,position:pos(-32,0,-32)}));
      must(w.insert(e,og.GroundCover,{instances:bank,kind,colorVariation:0.48}));
      must(w.insert(e,og.CoverMesh,{geometry,material:materials[i%2]}));
    }
  }
  const fields=new Float32Array(bed.length*2);
  for(const [i,m] of moisture.entries()){
      const x=i%columns/4-32,z=Math.floor(i/columns)/4-32;
      // Reserve the mill yard and the approaches to the masonry, including crown reach.
      const yard=Math.hypot(x-4.7,z-8.2)-5.4;
      const gate=Math.hypot(Math.abs(x)-3.1,z-3.5)-3.2;
      const edge=Math.min(yard,gate,Math.abs(x)-2.2,Math.abs(z+6)-1.2);
      fields[i]=bed[i]>10?0:m*Math.max(0,Math.min(1,edge/1.2));
      if(Math.abs(x)>=32||Math.abs(z)>=32)continue;
      const gradient=2*Math.hypot(bed[i+1]-bed[i-1],bed[i+columns]-bed[i-columns]);
      if((Math.abs(x)>6.8||z< -9)&&gradient<0.94&&(basin.shore?.[i]??10)>1.6&&m<0.67)
        fields[bed.length+i]=fields[i]*Math.min(1,(0.94-gradient)/0.23);
  }
  const vegetation=must(og.procgen.place({columns,rows,spacingX:0.25,spacingZ:0.25,heights:bed,fields,layers:[
      {kind:1,seed:723,radius:0.5,minScale:0.44,maxScale:1.4,density:[{field:0,min:0.36,max:1,fade:0.2}],clusterScale:2,clusterThreshold:0.46},
      {kind:2,seed:418,radius:1.62,minScale:0.32,maxScale:0.78,density:[{field:0,min:0.31,max:1,fade:0.22}]},
      {kind:3,seed:92,radius:5.6,minScale:0.42,maxScale:0.95,scaleJitter:0.18,tilt:4,sink:0.08,density:[{field:1,min:0.21,fade:0.08,max:0.5}]},
    ]}));
  const sites=new DataView(vegetation.instances.buffer,vegetation.instances.byteOffset,vegetation.instances.byteLength);
  for(let i=0;i<sites.byteLength;i+=32){
    if(sites.getUint16(i+26,true)!==3)continue;
    const hash=Math.imul(sites.getUint32(i,true),73856093)^Math.imul(sites.getUint32(i+8,true),19349663);
    sites.setUint16(i+26,3+(hash>>>30),true);
  }
  const grove=must(og.terrain.createInstances(w,vegetation.instances));
  for(const [kind,species] of [[1,'fern'],[2,'shrub'],[3,'fir'],[4,'fir'],[5,'fir'],[6,'fir'],[7,'daisy']] as const){
    const plant=must(og.procgen.plant({kind:species,seed:89+kind,botanical:species!=='fir'}));
    const image=(name:string,p:PlantImage,linear=false)=>must(og.load.imagePixels(w,`${species}/${kind}/${name}`,{width:p.side,height:p.side,rgba:p.rgba,kind:linear?'linear':'color'})).texture;
    for(const key of ['wood','leaves'] as const){
      const part=plant[key],leaves=key==='leaves';
      if(!part?.indices.length)continue;
      function upload(p:typeof plant.wood){
        const geometry=must(og.render.bufferGeometry(w,{positions:p.positions,normals:p.normals,indices:p.indices,uvs:p.uvs,colors:p.colors.length?p.colors:null,physics:false}));
        must(og.render.setGeometryFoliage(w,geometry,{pivots:p.windPivot,anchors:p.windLeaf,leaves,season:plant.leafSeason,crown:plant.crown}));
        return geometry;
      }
      const t=plant.textures;
      const material=must(og.render.standardMaterial(w,leaves?{side:'double',color:species==='fir'?{r:0.29,g:0.38,b:0.32}:species==='daisy'?{r:1,g:1,b:1}:{r:0.53,g:0.61,b:0.46},foliage:{translucency:plant.translucency,thicknessFromRoughness:!!t.finish},
        ...(t.finish?{roughness:1,roughnessMap:image('finish',t.finish,true)}:{roughness:0.8}),
        ...(t.leafNormal?{normalMap:image('veins',t.leafNormal,true)}:{}),...(t.leaves?{map:image('leaf',t.leaves),alphaTest:0.5}:{})}:
        {roughness:0.87,map:image('stem',t.bark),normalMap:image('normal',t.barkNormal,true)}));
      if(species==='daisy'){
        const geometry=upload(part);
        for(const [x,z] of [[-2.25,-3],[-2.5,-3.25],[-2.25,-3.5]])mesh(geometry,material,pos(x,bed[(z+32)*4*columns+(x+32)*4],z));
        continue;
      }
      const [near,far]=plant.levels.filter(l=>l[key]?.indices.length);
      const coverMesh={geometry:upload(part),material,...(near?{coarse:upload(near[key]!),coarseError:near.error}:{}),...(far?{far:upload(far[key]!),farError:far.error}:{})};
      for(const instances of species==='fern'?[grove,bank]:[grove]){
        const e=must(w.spawn({name:`${instances===bank?'cliff-':''}${species}-${kind}-${key}`,position:pos(-32,0,-32)}));
        must(w.insert(e,og.GroundCover,{instances,kind:instances===bank?3:kind,colorVariation:0.32}));
        must(w.insert(e,og.CoverMesh,coverMesh));
      }
    }
  }
  const stone=surface('granite',0.31,0.253,0.2,732,0.012).material;
  for(const [z,ruin] of [[5,0],[2,0.46]]){
    const arch=must(og.procgen.arch({span:5.4,rise:2.35,depth:1.25,thickness:0.8,wedges:21,courses:6,joint:0.024,ruin}));
    const instances=must(og.terrain.createInstances(w,arch.standing.instances));
    for(const [kind,profile] of arch.profiles.entries()){
      const geometry=must(og.render.extrudeGeometry(w,{shapes:[profile],depth:arch.depth,bevelEnabled:true,bevelSize:0.006,bevelThickness:0.013,bevelSegments:3}));
      const e=must(w.spawn({name:`arch-${z}-${kind}`,position:pos(0,1.02,z)}));
      must(w.insert(e,og.GroundCover,{kind,instances,colorVariation:0.42}));
      must(w.insert(e,og.CoverMesh,{geometry,material:stone}));
    }
  }
  const iron=surface('metal',0.55,0.45,0.33,789,0.003).material;
  const oak=surface('wood',0.138,0.089,0.059,982,0.002).material;
  const plank=must(og.render.boxGeometry(w,{width:2.5,height:0.29,depth:0.15}));
  for(let j=0;j<7;j++)mesh(plank,oak,pos(4.7,1.93+j*0.3,6.86));
  const post=must(og.render.boxGeometry(w,{width:0.24,height:3.3,depth:0.32}));
  for(const x of [3.53,5.87])mesh(post,oak,pos(x,2.22,6.77));
  const shaft=must(og.render.cylinderGeometry(w,{radiusTop:0.073,radiusBottom:0.073,height:0.32,radialSegments:48}));
  for(const [teeth,x] of [[36,4.4],[20,5.24]]){
    const gear=must(og.procgen.gear({teeth,module:0.03,bore:0.075,samples:6}));
    const angle=teeth===20?Math.PI/teeth:0;
    const rotor=must(w.spawn({position:pos(x,2.95,6.99),quaternion:{x:0,y:0,z:Math.sin(angle/2),w:Math.cos(angle/2)}}));
    const geometry=must(og.render.extrudeGeometry(w,{shapes:[gear],depth:0.14,bevelEnabled:true,bevelThickness:0.002,bevelSize:0.001,bevelSegments:2}));
    must(w.insert(rotor,og.Mesh,{geometry,material:iron,castShadow:true,receiveShadow:true}));
    const pin=must(w.spawn({position:pos(x,2.95,7.03),quaternion:{x:Math.SQRT1_2,y:0,z:0,w:Math.SQRT1_2}}));
    must(w.insert(pin,og.Mesh,{geometry:shaft,material:iron,castShadow:true,receiveShadow:true}));
  }
  const positions:number[]=[],normals:number[]=[],indices:number[]=[];
  for(let j=0;j<=24;j++)for(let i=0;i<=48;i++){
    const x=i/60-0.4,y=j/60-0.2;
    positions.push(x,y,0.018*Math.sin(x*31+y*4)); normals.push(-0.558*Math.cos(x*31+y*4),-0.072*Math.cos(x*31+y*4),1);
    const a=j*49+i;
    if(i&&j)indices.push(a-50,a-49,a,a-50,a,a-1);
  }
  const scalp={positions:new Float32Array(positions),normals:new Float32Array(normals),indices:new Uint32Array(indices)};
  const maps=must(og.procgen.coat({...scalp,comb:v(0,-1,0),strokes:[{start:v(-0.4,0.14,0),end:v(0.4,-0.06,0),radius:0.16,length:1.7}]}));
  const coat=must(og.groom.create(w,scalp,{...maps,seed:371,guides:360,strands:39000,segments:9,length:0.047,width:0.00064,clump:0.27,curl:0.003}));
  const wool=must(og.render.standardMaterial(w,{color:{r:0.31,g:0.155,b:0.062},roughness:0.77,hair:1,side:'double'}));
  mesh(must(og.render.bufferGeometry(w,scalp)),oak,pos(4.6,2.25,7.36));
  mesh(coat,wool,pos(4.6,2.25,7.36));
}
