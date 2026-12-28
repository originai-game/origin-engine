# 山村，深秋下午四点半

没有图像模型，用文字代替设计图。

**时间与光**：太阳低悬，高约 28°，暖光从镜头左后方打在房子正面；谷底有一层薄雾，炊烟向东北飘。
**地**：山谷由北向南下降，溪水居中。东岸台地是村子，西岸是梯田，两侧和北端是林坡，最远处两层山脊隐在空气里。

由近到远：

| 画面里有什么 | 由什么画 |
|---|---|
| 青石板/卵石村道，路缘长草，车辙没有 | file:terrain/roads，layer 4，file:surface |
| 溪流：浅、清，砾石床，大石挡出白水 | file:terrain/water，og.TerrainWater，巨石 scatter |
| 石拱桥，通向西岸梯田 | roads.stoneBridge，scatter.roads |
| 夯土墙、毛石墙基、木楼层、小青瓦屋面的民居十余座，朝溪 | lib/house.ts 生成的 file:model |
| 檐下：玉米串、辣椒串、柴堆、竹筛、水缸、板凳、晾衣竿、红对联 | lib/house.ts 与 lib/props.ts |
| 干砌石挡墙、菜畦、竹篱 | file:model + scatter |
| 梯田：一半金黄稻，一半收割后的茬与草垛，石坎 | lib/land.ts 高度场，og.CoverBlades |
| 村口老樟树，屋后竹林，柿子树 | file:model/plant |
| 背竹篓的村民沿村道走上来 | file:model/human，lib/gait.ts 的行走片段，og.BoneAttachment |
| 松、阔叶混交林，有黄叶、枯木、灌木和蕨 | file:scatter stands |
| 远山两层 | 第二块 og.Terrain，自制林冠贴图 |
| 薄云，薄雾，炊烟 | og.Clouds，og.Fog，file:vfx |
