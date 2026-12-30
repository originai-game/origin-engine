import {file} from '@origingame/engine/author';
export default file.model({kind:'geometry',desc:{conform:'off',items:[{name:'flesh',input:{kind:'material',desc:{subsurface:0.6}}},
{name:'oilskin',input:{kind:'material',desc:{color:[0.62,0.33,0.03],roughness:0.36}}},
{name:'drill',input:{kind:'material',desc:{color:[0.13,0.19,0.25],roughness:0.88,normalMap:'assets/weave/normal.png'}}},
{name:'twill',input:{kind:'material',desc:{color:[0.09,0.075,0.06],roughness:0.9}}},
{name:'lycra',input:{kind:'material',desc:{color:[0.2,0.035,0.05],roughness:0.5}}},
{name:'leather',input:{kind:'material',desc:{color:[0.035,0.025,0.02],roughness:0.45}}},
{name:'person',input:{kind:'human',desc:{height:1.76,sex:-0.6,weight:0,features:{seed:9},hair:{},skin:{tone:0.55},materials:{skin:'flesh'},wear:[{name:'shoes',input:{kind:'shoes',desc:{laces:0,collar:0.5}},materials:{upper:'leather',sole:'leather'}},{name:'trousers',input:{kind:'bottom',desc:{thigh:0.18,knee:0.35,hem:0.7}},materials:{cloth:'drill'}},{name:'jacket',input:{kind:'top',desc:{length:0.7,sleeve:0.97,chest:0.14,hem:0.12,cuff:0.5,cuffBand:0.04,hemBand:0.04}},materials:{cloth:'drill'}}]}}}]}});
