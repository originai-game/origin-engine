import {file} from '@origingame/engine/author';
// A model to draw in place of a generated prototype (prototype-palette.test.ts).
export default file.model({kind:'geometry',desc:{items:[
  {name:'stone',input:{kind:'material',desc:{color:[0.4,0.4,0.38]}}},
  {name:'boulder',input:{kind:'part',desc:{material:'stone',geometry:{kind:'boxGeometry',desc:{width:1.4,height:0.8,depth:1.1}}}}},
]}});
