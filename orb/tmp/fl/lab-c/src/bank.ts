import {og,type RiverbedResult} from '@origingame/engine';

// All XZ coordinates are metres from the basin corner. The same local bins
// hold fines and exclusions; a large rock blocks every bin it overlaps.
export function bankRoots(river:RiverbedResult, habitat:Float32Array, debris:Uint8Array, columns:number){
  const {heights,inundation,boulders,placement}=river;
  const bins=new Map<number,{fines:number,stones:number[]}>();
  const cell=(x:number,z:number)=>Math.floor(x*4)+columns*Math.floor(z*4);
  function bin(i:number){
    let b=bins.get(i);
    if(!b){b={fines:0,stones:[]};bins.set(i,b);}
    return b;
  }
  function block(x:number,z:number,r:number){
    for(let v=Math.floor((z-r)*4);v<=Math.floor((z+r)*4);v++)
      for(let u=Math.floor((x-r)*4);u<=Math.floor((x+r)*4);u++)bin(u+columns*v).stones.push(x,z,r*r);
  }
  for(const {mesh:{positions:p}} of boulders){
    let left=Infinity,right=-Infinity,near=Infinity,far=-Infinity;
    for(let i=0;i<p.length;i+=3){
      left=Math.min(left,p[i]);right=Math.max(right,p[i]);near=Math.min(near,p[i+2]);far=Math.max(far,p[i+2]);
    }
    block((left+right)/2,(near+far)/2,Math.hypot(right-left,far-near)/2+0.012);
  }
  for(const bytes of [placement.instances,debris]){
    const view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
    for(let i=0;i<bytes.length;i+=32){
      if(bytes===placement.instances&&view.getUint16(i+26,true)===3)continue;
      const x=view.getFloat32(i,true),z=view.getFloat32(i+8,true);
      // Positive normal binary16 scales in the engine's placement stream.
      const bits=view.getUint16(i+20,true);
      const width=(1+(bits&1023)/1024)*2**((bits>>10)-15)*(bytes===debris?0.98:1);
      if(width<0.023){if(bytes===placement.instances)bin(cell(x,z)).fines++;}
      else block(x,z,width*0.56+0.009);
    }
  }
  const placed=og.procgen.place({columns,rows:heights.length/columns,spacingX:0.25,spacingZ:0.25,heights,fields:habitat,
    layers:[{kind:0,seed:413,radius:0.082,clusterScale:0.72,clusterThreshold:0.32,density:[{field:0,min:0.46,max:1,fade:0.46}]}]});
  if(!placed.ok)throw Error(placed.reason);
  const bytes=placed.value.instances,view=new DataView(bytes.buffer,bytes.byteOffset,bytes.byteLength);
  const roots:number[]=[];
  candidate:for(let i=0;i<bytes.length;i+=32){
    const x=view.getFloat32(i,true),z=view.getFloat32(i+8,true),j=cell(x,z),b=bins.get(j);
    if(!b||b.fines<2)continue;
    const flood=Math.max(inundation[j],inundation[j+1],inundation[j+columns],inundation[j+columns+1]);
    if(flood>=0.9)continue;
    const s=b.stones;
    for(let k=0;k<s.length;k+=3)if((x-s[k])**2+(z-s[k+1])**2<=s[k+2])continue candidate;
    const length=(0.12+0.09*Math.min(1,b.fines/12))*(1-0.48*flood);
    roots.push(x,view.getFloat32(i+4,true),z,length);
  }
  return new Float32Array(roots);
}
