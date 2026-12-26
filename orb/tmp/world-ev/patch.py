p='/tmp/world-night/src/main.ts'; s=open(p).read()
s=s.replace("start:9.5","start:20.6").replace("commands:{...views,","commands:{...views,...night,").replace("export default og.game({","""function lamp(w:World,x:number,y:number,z:number,intensity:number,distance:number,r=1,g=0.74,b=0.44){
  const e=must(w.spawn({position:v(x+120,y,z)}));
  must(w.insert(e,og.PointLight,{color:{r,g,b},intensity,distance,radius:0.05,castShadow:true}));
}
function top(w:World,x:number,z:number){
  for(let y=4;y>-1;y-=0.05){const at=must(og.physics.water(w,v(x+120,y,z)));if(at)return at.height;}
  throw Error(`no water at ${x} ${z}`);
}
const night={
  probe(w:World){for(let z=-6;z<=3;z+=0.5){let row=`${z}: `;for(let x=-3;x<=3;x+=0.5){let y=0;
    for(let q=4;q>-1&&!y;q-=0.05){const at=must(og.physics.water(w,v(x+120,q,z)));if(at)y=at.height;}
    row+=y?y.toFixed(2)+' ':' --  ';}console.log(row);}},
};
export default og.game({""")
open(p,'w').write(s)
