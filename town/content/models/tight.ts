import {file} from '@origingame/engine/author';
export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'flesh',input:{kind:'material',desc:{subsurface:0.6}}},
{name:'oilskin',input:{kind:'material',desc:{color:[0.62,0.33,0.03],roughness:0.36}}},
{name:'drill',input:{kind:'material',desc:{color:[0.13,0.19,0.25],roughness:0.88,normalMap:'assets/weave/normal.png'}}},
{name:'twill',input:{kind:'material',desc:{color:[0.09,0.075,0.06],roughness:0.9}}},
{name:'lycra',input:{kind:'material',desc:{color:[0.2,0.035,0.05],roughness:0.5}}},
{name:'leather',input:{kind:'material',desc:{color:[0.035,0.025,0.02],roughness:0.45}}},
{name:'person',input:{kind:'human',desc:{height:1.7,sex:0.9,weight:-0.2,features:{seed:12},hair:{},skin:{tone:0.25},materials:{skin:'flesh'},wear:[{name:'shoes',input:{kind:'shoes',desc:{laces:0,collar:0.5}},materials:{upper:'leather',sole:'leather'}},{name:'tights',thickness:0.0005,input:{kind:'bottom',desc:{hip:0,thigh:0,knee:0,hem:0.05,hang:0}},materials:{cloth:'lycra'}},{name:'top',thickness:0.0005,input:{kind:'top',desc:{length:0.5,sleeve:0.97,chest:0,hem:0,cuff:0.05,hang:0}},materials:{cloth:'lycra'}}]}}}]}});
