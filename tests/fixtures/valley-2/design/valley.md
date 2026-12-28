# 河谷森林，九月上午 9:06

站在河边齐眼高处往上游看，太阳从右前方的山脊上斜照进来。

- 地：河边是粗砾石和细沙，往外一条湿草甸，再往外是落叶腐土的林下；山坡变陡处露岩，陡壁成层，脚下有碎石坡。
- 水：河宽 6 到 13 m，深不过 1.3 m，清得见底；浅滩处翻白，深潭处暗绿；大石头半露在水里，朝上的面长苔。上游几条小溪汇入。
- 树：云杉为主，老的 24 m，幼的成丛；河边和林缘是刚转黄的桦树，岸边灌柳；有枯立木、倒木。
- 林下：蕨、灌木、苔藓、小石头，林中空地有草；岸边浅水有芦苇，草甸有白花。
- 天和空气：晴，少量积云；河面和谷底一层薄晨雾，远山一层淡过一层；微风，草和树梢在动。
- 光：低角度暖光，树影长长横在草甸上，背光的叶子透亮，阴影偏冷。
- 小东西：逆光里飞的小虫和花粉，偶尔落下的黄叶。

## 由近到远，各由什么画

| 看到的 | 条目 |
|---|---|
| 山谷、支沟、陡壁、河床 | file:terrain（heightfield、gullies、erosion、water、cliffs、materials） |
| 谷外的远山 | 第二块 file.terrain，6 km |
| 河 | og.Water + og.TerrainWater |
| 河石、岸石、林下石 | og.render.rockGeometry + file:shader（苔、水线湿痕）+ og.CoverMesh；大石是带碰撞的实体 |
| 云杉、桦、枯木、倒木、灌木 | file:model/plant + file:scatter 的 stands |
| 草甸、野花、蕨、芦苇、林下草本 | og.GroundCover、og.CoverBlades、og.CoverModel、og.procgen.herbCards |
| 晨雾 | og.Fog（高度雾，patches） |
| 小虫、花粉、落叶 | file:particles |
| 时刻、季节、云、风 | og.DayNight、og.Season、og.Clouds、og.Wind |
| 水声、风声 | og.audio.createLiveSynth、og.physics.breakingWater |
