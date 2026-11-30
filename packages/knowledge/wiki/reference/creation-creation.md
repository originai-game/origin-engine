<!-- Generated from the built-in catalogue owners by og api gen. -->

<a id="creation-creation"></a>
### `creation`

Creation options, labels, defaults and compatibility matrix.

```json
{
  "compat": {
    "fields": [
      "form",
      "genre",
      "view",
      "look",
      "variant",
      "ui",
      "platform",
      "input",
      "players",
      "lang",
      "music"
    ],
    "formViews": {
      "2.5d": [
        "isometric-2.5d"
      ],
      "2d": [
        "side-2d",
        "top-down-2d"
      ],
      "3d": [
        "third-person-3d",
        "first-person-3d"
      ]
    },
    "genreDefaultView": {
      "action-platformer": {
        "2.5d": "isometric-2.5d",
        "2d": "side-2d",
        "3d": "third-person-3d"
      },
      "arena": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "idle": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "interactive-film": {},
      "open-world": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "puzzle-match": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "racing": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "rhythm": {
        "2.5d": "isometric-2.5d",
        "2d": "side-2d",
        "3d": "third-person-3d"
      },
      "roguelike-card": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "rpg": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "runner": {
        "2.5d": "isometric-2.5d",
        "2d": "side-2d",
        "3d": "third-person-3d"
      },
      "shooter": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      },
      "strategy-tower-defense": {
        "2.5d": "isometric-2.5d",
        "2d": "top-down-2d",
        "3d": "third-person-3d"
      }
    },
    "genreViews": {
      "action-platformer": [
        "side-2d",
        "third-person-3d",
        "isometric-2.5d",
        "top-down-2d",
        "first-person-3d"
      ],
      "arena": [
        "top-down-2d",
        "isometric-2.5d",
        "third-person-3d",
        "side-2d",
        "first-person-3d"
      ],
      "idle": [
        "top-down-2d",
        "side-2d",
        "isometric-2.5d",
        "third-person-3d",
        "first-person-3d"
      ],
      "interactive-film": [],
      "open-world": [
        "third-person-3d",
        "isometric-2.5d",
        "top-down-2d",
        "first-person-3d",
        "side-2d"
      ],
      "puzzle-match": [
        "top-down-2d",
        "isometric-2.5d",
        "side-2d",
        "third-person-3d",
        "first-person-3d"
      ],
      "racing": [
        "third-person-3d",
        "top-down-2d",
        "isometric-2.5d",
        "first-person-3d",
        "side-2d"
      ],
      "rhythm": [
        "side-2d",
        "top-down-2d",
        "third-person-3d",
        "isometric-2.5d",
        "first-person-3d"
      ],
      "roguelike-card": [
        "top-down-2d",
        "side-2d",
        "isometric-2.5d",
        "third-person-3d",
        "first-person-3d"
      ],
      "rpg": [
        "isometric-2.5d",
        "top-down-2d",
        "third-person-3d",
        "side-2d",
        "first-person-3d"
      ],
      "runner": [
        "side-2d",
        "third-person-3d",
        "top-down-2d",
        "isometric-2.5d",
        "first-person-3d"
      ],
      "shooter": [
        "third-person-3d",
        "first-person-3d",
        "top-down-2d",
        "side-2d",
        "isometric-2.5d"
      ],
      "strategy-tower-defense": [
        "isometric-2.5d",
        "top-down-2d",
        "third-person-3d",
        "side-2d",
        "first-person-3d"
      ]
    },
    "kits": {
      "action-platformer": {
        "forms": [
          "2d",
          "2.5d",
          "3d"
        ],
        "views": [
          "side-2d",
          "isometric-2.5d",
          "third-person-3d"
        ]
      },
      "arena": {
        "forms": [
          "2d"
        ]
      },
      "idle": {
        "forms": [
          "2d"
        ]
      },
      "interactive-film": {
        "forms": [
          "2d",
          "2.5d",
          "3d"
        ]
      },
      "puzzle-match": {
        "forms": [
          "2d"
        ]
      },
      "racing": {
        "forms": [
          "2d"
        ]
      },
      "rhythm": {
        "forms": [
          "2d"
        ]
      },
      "roguelike-card": {
        "forms": [
          "2d"
        ]
      },
      "rpg": {
        "forms": [
          "3d",
          "2.5d",
          "2d"
        ],
        "views": [
          "third-person-3d",
          "isometric-2.5d",
          "top-down-2d"
        ]
      },
      "shooter": {
        "forms": [
          "3d",
          "2.5d",
          "2d"
        ],
        "views": [
          "third-person-3d",
          "first-person-3d",
          "isometric-2.5d",
          "top-down-2d"
        ]
      },
      "strategy-tower-defense": {
        "forms": [
          "2d"
        ]
      }
    },
    "looks": {
      "anime": {
        "forms": [
          "2d",
          "2.5d",
          "3d"
        ],
        "ui": "anime",
        "variants": [],
        "views": [
          "side-2d",
          "isometric-2.5d",
          "third-person-3d",
          "first-person-3d"
        ]
      },
      "cartoon": {
        "forms": [
          "2d",
          "2.5d",
          "3d"
        ],
        "ui": "cartoon",
        "variants": [],
        "views": [
          "side-2d",
          "top-down-2d",
          "isometric-2.5d",
          "third-person-3d",
          "first-person-3d"
        ]
      },
      "low-poly": {
        "forms": [
          "2.5d",
          "3d"
        ],
        "ui": "candy",
        "variants": [],
        "views": [
          "isometric-2.5d",
          "third-person-3d",
          "first-person-3d"
        ]
      },
      "neon": {
        "forms": [
          "2d",
          "3d"
        ],
        "ui": "neon",
        "variants": [],
        "views": [
          "side-2d",
          "top-down-2d",
          "third-person-3d"
        ]
      },
      "none": {
        "forms": [
          "2d",
          "2.5d",
          "3d"
        ],
        "ui": "default",
        "variants": [],
        "views": [
          "side-2d",
          "top-down-2d",
          "isometric-2.5d",
          "third-person-3d",
          "first-person-3d"
        ]
      },
      "pixel": {
        "forms": [
          "2d"
        ],
        "ui": "pixel",
        "variants": [],
        "views": [
          "side-2d",
          "top-down-2d"
        ]
      }
    }
  },
  "defaults": {
    "byForm": {
      "2.5d": {
        "form": "2.5d",
        "genre": "action-platformer",
        "input": "keyboard-mouse",
        "lang": [
          "en"
        ],
        "music": "ambient",
        "platform": "desktop",
        "players": "single",
        "ui": "default",
        "view": "isometric-2.5d"
      },
      "2d": {
        "form": "2d",
        "genre": "action-platformer",
        "input": "keyboard-mouse",
        "lang": [
          "en"
        ],
        "music": "ambient",
        "platform": "desktop",
        "players": "single",
        "ui": "default",
        "view": "side-2d"
      },
      "3d": {
        "form": "3d",
        "genre": "action-platformer",
        "input": "keyboard-mouse",
        "lang": [
          "en"
        ],
        "music": "ambient",
        "platform": "desktop",
        "players": "single",
        "ui": "default",
        "view": "third-person-3d"
      }
    },
    "form": "3d"
  },
  "more": [
    "view",
    "platform",
    "input",
    "players",
    "lang",
    "music"
  ],
  "options": {
    "form": [
      {
        "description": {
          "en": "Flat sprites and tiles, seen from the side or from above.",
          "zh-CN": "平面的精灵与瓦片，从侧面或上方观察。"
        },
        "id": "2d",
        "label": {
          "en": "2D",
          "zh-CN": "2D"
        }
      },
      {
        "description": {
          "en": "A 3D world seen through a fixed angled camera.",
          "zh-CN": "通过固定斜角镜头观察的三维世界。"
        },
        "id": "2.5d",
        "label": {
          "en": "2.5D",
          "zh-CN": "2.5D"
        }
      },
      {
        "description": {
          "en": "A 3D world the camera moves through.",
          "zh-CN": "镜头可在其中自由移动的三维世界。"
        },
        "id": "3d",
        "label": {
          "en": "3D",
          "zh-CN": "3D"
        }
      }
    ],
    "genre": [
      {
        "description": {
          "en": "A story told in segments that branch on the player's choices: footage, live scenes and playable levels.",
          "zh-CN": "随玩家选择分支的影像剧情（形式为互动影游）。"
        },
        "id": "interactive-film",
        "label": {
          "en": "Interactive film",
          "zh-CN": "互动影游"
        }
      },
      {
        "description": {
          "en": "Run, jump and fight through obstacles.",
          "zh-CN": "奔跑、跳跃并战胜沿途的障碍。"
        },
        "id": "action-platformer",
        "label": {
          "en": "Action platformer",
          "zh-CN": "动作平台"
        }
      },
      {
        "description": {
          "en": "Aim and shoot while managing movement and cover.",
          "zh-CN": "瞄准射击，配合移动与掩护。"
        },
        "id": "shooter",
        "label": {
          "en": "Shooter",
          "zh-CN": "射击"
        }
      },
      {
        "description": {
          "en": "Develop characters through quests and combat.",
          "zh-CN": "通过任务与战斗培养角色。"
        },
        "id": "rpg",
        "label": {
          "en": "Role-playing",
          "zh-CN": "角色扮演"
        }
      },
      {
        "description": {
          "en": "Solve spatial puzzles or match pieces.",
          "zh-CN": "解决空间谜题或匹配消除方块。"
        },
        "id": "puzzle-match",
        "label": {
          "en": "Puzzle and matching",
          "zh-CN": "解谜消除"
        }
      },
      {
        "description": {
          "en": "Plan defenses and manage units or resources.",
          "zh-CN": "布置防线，管理单位或资源。"
        },
        "id": "strategy-tower-defense",
        "label": {
          "en": "Strategy and tower defense",
          "zh-CN": "策略塔防"
        }
      },
      {
        "description": {
          "en": "Steer through courses and compete for time.",
          "zh-CN": "驾驭赛道，争取更快的成绩。"
        },
        "id": "racing",
        "label": {
          "en": "Racing",
          "zh-CN": "竞速"
        }
      },
      {
        "description": {
          "en": "Keep moving while dodging hazards and collecting rewards.",
          "zh-CN": "持续前进，躲避危险并收集奖励。"
        },
        "id": "runner",
        "label": {
          "en": "Runner",
          "zh-CN": "跑酷"
        }
      },
      {
        "description": {
          "en": "Build a deck across runs with changing encounters.",
          "zh-CN": "在变化的冒险中构筑牌组。"
        },
        "id": "roguelike-card",
        "label": {
          "en": "Roguelike cards",
          "zh-CN": "肉鸽卡牌"
        }
      },
      {
        "description": {
          "en": "Accumulate progress and upgrades, including offline gains.",
          "zh-CN": "积累进度与升级，支持离线收益。"
        },
        "id": "idle",
        "label": {
          "en": "Idle",
          "zh-CN": "放置"
        }
      },
      {
        "description": {
          "en": "Time actions to musical beats.",
          "zh-CN": "跟随音乐节拍完成操作。"
        },
        "id": "rhythm",
        "label": {
          "en": "Rhythm",
          "zh-CN": "节奏"
        }
      },
      {
        "description": {
          "en": "Compete in short encounters inside a bounded arena.",
          "zh-CN": "在限定场地中进行短局对战。"
        },
        "id": "arena",
        "label": {
          "en": "Arena",
          "zh-CN": "竞技场"
        }
      },
      {
        "description": {
          "en": "Explore a connected world at your own pace.",
          "zh-CN": "按自己的节奏探索连贯的世界。"
        },
        "id": "open-world",
        "label": {
          "en": "Open world",
          "zh-CN": "开放世界"
        }
      }
    ],
    "input": [
      {
        "description": {
          "en": "Use on-screen movement and action controls.",
          "zh-CN": "使用屏幕上的移动与动作控件。"
        },
        "id": "touch",
        "label": {
          "en": "Touch",
          "zh-CN": "触控"
        }
      },
      {
        "description": {
          "en": "Use keyboard movement and mouse controls.",
          "zh-CN": "使用键盘移动与鼠标操作。"
        },
        "id": "keyboard-mouse",
        "label": {
          "en": "Keyboard and mouse",
          "zh-CN": "键盘鼠标"
        }
      },
      {
        "description": {
          "en": "Use controller sticks and buttons.",
          "zh-CN": "使用手柄摇杆与按键。"
        },
        "id": "gamepad",
        "label": {
          "en": "Gamepad",
          "zh-CN": "手柄"
        }
      }
    ],
    "look": [
      {
        "description": {
          "en": "The engine's realistic rendering, without a stylised look or art contract.",
          "zh-CN": "引擎原生写实渲染，不附加风格化外观或美术约束。"
        },
        "id": "none",
        "label": {
          "en": "Realistic (engine default)",
          "zh-CN": "写实（引擎默认）"
        },
        "preview": {
          "path": "previews/realistic-default.webp"
        },
        "variants": []
      },
      {
        "description": {
          "en": "Simple chunky models, visible planar facets and clean toy-bright material colours; soft contact shadows anchor every piece without blurring the playfield.",
          "zh-CN": "简洁厚实的造型、可见切面与玩具般明亮的材质色；柔和接触阴影，清晰的游戏区域。"
        },
        "id": "low-poly",
        "label": {
          "en": "Low-poly",
          "zh-CN": "低模"
        },
        "preview": {
          "path": "previews/low-poly.webp"
        },
        "variants": []
      },
      {
        "description": {
          "en": "Clean exaggerated shapes with warm dark contours and two or three flat tones per material: illustrated sprites in 2D, cel-shaded outlined models in 3D.",
          "zh-CN": "二维平涂插画与三维赛璐璐描边共用夸张造型、两三个色阶与暖深色轮廓。"
        },
        "id": "cartoon",
        "label": {
          "en": "Cartoon",
          "zh-CN": "卡通"
        },
        "preview": {
          "path": "previews/cartoon.webp"
        },
        "variants": []
      },
      {
        "description": {
          "en": "Expressive drawn characters and clean cel bands with cool violet shadows, delicate dark contours and luminous skies; side-view illustration in 2D and cel-shaded volumes in 3D.",
          "zh-CN": "二维横版动画绘画与三维赛璐璐体积，冷紫阴影、细致轮廓与明亮天空。"
        },
        "id": "anime",
        "label": {
          "en": "Anime",
          "zh-CN": "二次元"
        },
        "preview": {
          "path": "previews/anime.webp"
        },
        "variants": []
      },
      {
        "description": {
          "en": "Crisp sprites and tiles with stepped colour ramps on a strict pixel grid, drawn from the side with parallax or from above with upright y-sorted figures and readable paths.",
          "zh-CN": "严格像素网格、阶梯色阶；横版视差与俯视瓦片地图直接由视角选择。"
        },
        "id": "pixel",
        "label": {
          "en": "Pixel",
          "zh-CN": "像素"
        },
        "preview": {
          "path": "previews/pixel.webp"
        },
        "variants": []
      },
      {
        "description": {
          "en": "Luminous vector lines, grids and bright particles on dark fields; colour-coded silhouettes and restrained halos keep every shape legible.",
          "zh-CN": "暗色背景上的发光细线、网格与明亮粒子；光晕不掩盖轮廓。"
        },
        "id": "neon",
        "label": {
          "en": "Neon",
          "zh-CN": "霓虹"
        },
        "preview": {
          "path": "previews/neon.webp"
        },
        "variants": []
      }
    ],
    "music": [
      {
        "description": {
          "en": "Retro synthesized tones and short melodic loops.",
          "zh-CN": "复古合成音色与短旋律循环。"
        },
        "id": "chiptune",
        "label": {
          "en": "Chiptune",
          "zh-CN": "芯片音乐"
        }
      },
      {
        "description": {
          "en": "Strings, brass and orchestral percussion.",
          "zh-CN": "弦乐、铜管与管弦打击乐。"
        },
        "id": "orchestral",
        "label": {
          "en": "Orchestral",
          "zh-CN": "管弦乐"
        }
      },
      {
        "description": {
          "en": "Synthesizers and electronic rhythms.",
          "zh-CN": "合成器音色与电子节奏。"
        },
        "id": "electronic",
        "label": {
          "en": "Electronic",
          "zh-CN": "电子乐"
        }
      },
      {
        "description": {
          "en": "Slow textures that support the scene.",
          "zh-CN": "以缓慢的音色层次烘托场景。"
        },
        "id": "ambient",
        "label": {
          "en": "Ambient",
          "zh-CN": "氛围音乐"
        }
      },
      {
        "description": {
          "en": "Acoustic instruments and traditional melodies.",
          "zh-CN": "原声乐器与传统旋律。"
        },
        "id": "folk",
        "label": {
          "en": "Folk",
          "zh-CN": "民谣"
        }
      },
      {
        "description": {
          "en": "Guitars, bass and driving drums.",
          "zh-CN": "吉他、贝斯与有力的鼓点。"
        },
        "id": "rock",
        "label": {
          "en": "Rock",
          "zh-CN": "摇滚"
        }
      }
    ],
    "platform": [
      {
        "description": {
          "en": "A tall mobile screen with touch by default.",
          "zh-CN": "纵向手机画面，默认触控。"
        },
        "id": "phone-portrait",
        "label": {
          "en": "Phone portrait",
          "zh-CN": "手机竖屏"
        }
      },
      {
        "description": {
          "en": "A wide mobile screen with touch by default.",
          "zh-CN": "横向手机画面，默认触控。"
        },
        "id": "phone-landscape",
        "label": {
          "en": "Phone landscape",
          "zh-CN": "手机横屏"
        }
      },
      {
        "description": {
          "en": "A desktop screen with keyboard and mouse by default.",
          "zh-CN": "桌面画面，默认键盘鼠标。"
        },
        "id": "desktop",
        "label": {
          "en": "Desktop",
          "zh-CN": "桌面"
        }
      },
      {
        "description": {
          "en": "Adapt to different screens; default to keyboard and mouse.",
          "zh-CN": "适应不同屏幕，默认键盘鼠标。"
        },
        "id": "multi",
        "label": {
          "en": "Multiple platforms",
          "zh-CN": "多平台"
        }
      }
    ],
    "players": [
      {
        "description": {
          "en": "One locally controlled player.",
          "zh-CN": "一名本地控制的玩家。"
        },
        "id": "single",
        "label": {
          "en": "Single player",
          "zh-CN": "单人"
        }
      },
      {
        "description": {
          "en": "Two players share one device.",
          "zh-CN": "两名玩家共用一台设备。"
        },
        "id": "local-multiplayer",
        "label": {
          "en": "Local multiplayer",
          "zh-CN": "本地多人"
        }
      },
      {
        "description": {
          "en": "Players join a deterministic lockstep room.",
          "zh-CN": "玩家加入确定性锁步同步房间。"
        },
        "id": "online-lockstep",
        "label": {
          "en": "Online multiplayer",
          "zh-CN": "联网多人"
        }
      }
    ],
    "ui": [
      {
        "description": {
          "en": "The engine core UI with its built-in components.",
          "zh-CN": "引擎核心界面及其内置组件。"
        },
        "id": "default",
        "label": {
          "en": "Core default",
          "zh-CN": "核心默认"
        },
        "preview": {
          "path": "previews/ui/default.webp"
        }
      },
      {
        "description": {
          "en": "Dark translucent glass, soft corners and clean sans type.",
          "zh-CN": "深色半透明玻璃、柔和圆角与简洁无衬线字体。"
        },
        "id": "anime",
        "label": {
          "en": "Anime",
          "zh-CN": "二次元"
        },
        "preview": {
          "path": "previews/ui/anime.webp"
        }
      },
      {
        "description": {
          "en": "Glossy toy-plastic pills with a deep lip, a yellow pill for the current choice and fat rounded lettering.",
          "zh-CN": "带厚底边的光泽玩具塑料药丸按钮、黄色药丸标示当前项与圆胖字体。"
        },
        "id": "candy",
        "label": {
          "en": "Candy",
          "zh-CN": "糖果"
        },
        "preview": {
          "path": "previews/ui/candy.webp"
        }
      },
      {
        "description": {
          "en": "Cream panels under an orange header, thick outlines round glossy coloured buttons and chunky capitals.",
          "zh-CN": "橙色标题栏下的奶油色面板、粗描边的光泽彩色按钮与粗壮大写字。"
        },
        "id": "cartoon",
        "label": {
          "en": "Cartoon",
          "zh-CN": "卡通"
        },
        "preview": {
          "path": "previews/ui/cartoon.webp"
        }
      },
      {
        "description": {
          "en": "Bevelled wood, round corners and a classic serif.",
          "zh-CN": "带倒角的木质面板、圆角与经典衬线字体。"
        },
        "id": "fantasy",
        "label": {
          "en": "Fantasy",
          "zh-CN": "奇幻"
        },
        "preview": {
          "path": "previews/ui/fantasy.webp"
        }
      },
      {
        "description": {
          "en": "Glowing line frames on black, wide technical capitals and a lit underline.",
          "zh-CN": "黑底发光线框、宽体技术大写字与发光下划线。"
        },
        "id": "neon",
        "label": {
          "en": "Neon",
          "zh-CN": "霓虹"
        },
        "preview": {
          "path": "previews/ui/neon.webp"
        }
      },
      {
        "description": {
          "en": "Carved wood frames around parchment, a sword cursor, a pixel face and stepped motion.",
          "zh-CN": "羊皮纸外的雕木像素框、剑形光标、像素字体与逐帧动效。"
        },
        "id": "pixel",
        "label": {
          "en": "Pixel",
          "zh-CN": "像素"
        },
        "preview": {
          "path": "previews/ui/pixel.webp"
        }
      }
    ],
    "view": [
      {
        "description": {
          "en": "See movement and jumps from the side.",
          "zh-CN": "从侧面观察移动与跳跃。"
        },
        "form": "2d",
        "id": "side-2d",
        "label": {
          "en": "2D side view",
          "zh-CN": "2D 横版"
        }
      },
      {
        "description": {
          "en": "See a flat playfield from above.",
          "zh-CN": "从上方观察平面的游戏场地。"
        },
        "form": "2d",
        "id": "top-down-2d",
        "label": {
          "en": "2D top-down",
          "zh-CN": "2D 俯视"
        }
      },
      {
        "description": {
          "en": "View a 3D world from a fixed angled camera.",
          "zh-CN": "通过固定斜角镜头观察三维世界。"
        },
        "form": "2.5d",
        "id": "isometric-2.5d",
        "label": {
          "en": "Isometric",
          "zh-CN": "等距 2.5D"
        }
      },
      {
        "description": {
          "en": "Follow the character from an outside camera.",
          "zh-CN": "通过角色外部的镜头跟随角色。"
        },
        "form": "3d",
        "id": "third-person-3d",
        "label": {
          "en": "3D third person",
          "zh-CN": "3D 第三人称"
        }
      },
      {
        "description": {
          "en": "Look through the controlled character's eyes.",
          "zh-CN": "通过受控角色的双眼观察世界。"
        },
        "form": "3d",
        "id": "first-person-3d",
        "label": {
          "en": "3D first person",
          "zh-CN": "3D 第一人称"
        }
      }
    ]
  },
  "order": [
    "form",
    "genre",
    "look",
    "variant",
    "ui"
  ],
  "schema": {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "additionalProperties": false,
    "allOf": [
      {
        "if": {
          "properties": {
            "genre": {
              "not": {
                "const": "interactive-film"
              }
            }
          }
        },
        "then": {
          "required": [
            "view"
          ]
        }
      },
      {
        "if": {
          "properties": {
            "look": {
              "const": "none"
            }
          }
        },
        "then": {
          "not": {
            "required": [
              "variant"
            ]
          }
        }
      },
      {
        "if": {
          "properties": {
            "form": {
              "const": "2d"
            }
          }
        },
        "then": {
          "properties": {
            "view": {
              "enum": [
                "side-2d",
                "top-down-2d"
              ]
            }
          }
        }
      },
      {
        "if": {
          "properties": {
            "form": {
              "const": "2.5d"
            }
          }
        },
        "then": {
          "properties": {
            "view": {
              "enum": [
                "isometric-2.5d"
              ]
            }
          }
        }
      },
      {
        "if": {
          "properties": {
            "form": {
              "const": "3d"
            }
          }
        },
        "then": {
          "properties": {
            "view": {
              "enum": [
                "third-person-3d",
                "first-person-3d"
              ]
            }
          }
        }
      }
    ],
    "properties": {
      "form": {
        "enum": [
          "2d",
          "2.5d",
          "3d"
        ],
        "type": "string",
        "x-labels": {
          "2.5d": {
            "description": {
              "en": "A 3D world seen through a fixed angled camera.",
              "zh-CN": "通过固定斜角镜头观察的三维世界。"
            },
            "label": {
              "en": "2.5D",
              "zh-CN": "2.5D"
            }
          },
          "2d": {
            "description": {
              "en": "Flat sprites and tiles, seen from the side or from above.",
              "zh-CN": "平面的精灵与瓦片，从侧面或上方观察。"
            },
            "label": {
              "en": "2D",
              "zh-CN": "2D"
            }
          },
          "3d": {
            "description": {
              "en": "A 3D world the camera moves through.",
              "zh-CN": "镜头可在其中自由移动的三维世界。"
            },
            "label": {
              "en": "3D",
              "zh-CN": "3D"
            }
          }
        }
      },
      "genre": {
        "enum": [
          "interactive-film",
          "action-platformer",
          "shooter",
          "rpg",
          "puzzle-match",
          "strategy-tower-defense",
          "racing",
          "runner",
          "roguelike-card",
          "idle",
          "rhythm",
          "arena",
          "open-world"
        ],
        "type": "string",
        "x-labels": {
          "action-platformer": {
            "description": {
              "en": "Run, jump and fight through obstacles.",
              "zh-CN": "奔跑、跳跃并战胜沿途的障碍。"
            },
            "label": {
              "en": "Action platformer",
              "zh-CN": "动作平台"
            }
          },
          "arena": {
            "description": {
              "en": "Compete in short encounters inside a bounded arena.",
              "zh-CN": "在限定场地中进行短局对战。"
            },
            "label": {
              "en": "Arena",
              "zh-CN": "竞技场"
            }
          },
          "idle": {
            "description": {
              "en": "Accumulate progress and upgrades, including offline gains.",
              "zh-CN": "积累进度与升级，支持离线收益。"
            },
            "label": {
              "en": "Idle",
              "zh-CN": "放置"
            }
          },
          "interactive-film": {
            "description": {
              "en": "A story told in segments that branch on the player's choices: footage, live scenes and playable levels.",
              "zh-CN": "随玩家选择分支的影像剧情（形式为互动影游）。"
            },
            "label": {
              "en": "Interactive film",
              "zh-CN": "互动影游"
            }
          },
          "open-world": {
            "description": {
              "en": "Explore a connected world at your own pace.",
              "zh-CN": "按自己的节奏探索连贯的世界。"
            },
            "label": {
              "en": "Open world",
              "zh-CN": "开放世界"
            }
          },
          "puzzle-match": {
            "description": {
              "en": "Solve spatial puzzles or match pieces.",
              "zh-CN": "解决空间谜题或匹配消除方块。"
            },
            "label": {
              "en": "Puzzle and matching",
              "zh-CN": "解谜消除"
            }
          },
          "racing": {
            "description": {
              "en": "Steer through courses and compete for time.",
              "zh-CN": "驾驭赛道，争取更快的成绩。"
            },
            "label": {
              "en": "Racing",
              "zh-CN": "竞速"
            }
          },
          "rhythm": {
            "description": {
              "en": "Time actions to musical beats.",
              "zh-CN": "跟随音乐节拍完成操作。"
            },
            "label": {
              "en": "Rhythm",
              "zh-CN": "节奏"
            }
          },
          "roguelike-card": {
            "description": {
              "en": "Build a deck across runs with changing encounters.",
              "zh-CN": "在变化的冒险中构筑牌组。"
            },
            "label": {
              "en": "Roguelike cards",
              "zh-CN": "肉鸽卡牌"
            }
          },
          "rpg": {
            "description": {
              "en": "Develop characters through quests and combat.",
              "zh-CN": "通过任务与战斗培养角色。"
            },
            "label": {
              "en": "Role-playing",
              "zh-CN": "角色扮演"
            }
          },
          "runner": {
            "description": {
              "en": "Keep moving while dodging hazards and collecting rewards.",
              "zh-CN": "持续前进，躲避危险并收集奖励。"
            },
            "label": {
              "en": "Runner",
              "zh-CN": "跑酷"
            }
          },
          "shooter": {
            "description": {
              "en": "Aim and shoot while managing movement and cover.",
              "zh-CN": "瞄准射击，配合移动与掩护。"
            },
            "label": {
              "en": "Shooter",
              "zh-CN": "射击"
            }
          },
          "strategy-tower-defense": {
            "description": {
              "en": "Plan defenses and manage units or resources.",
              "zh-CN": "布置防线，管理单位或资源。"
            },
            "label": {
              "en": "Strategy and tower defense",
              "zh-CN": "策略塔防"
            }
          }
        }
      },
      "input": {
        "enum": [
          "touch",
          "keyboard-mouse",
          "gamepad"
        ],
        "type": "string",
        "x-labels": {
          "gamepad": {
            "description": {
              "en": "Use controller sticks and buttons.",
              "zh-CN": "使用手柄摇杆与按键。"
            },
            "label": {
              "en": "Gamepad",
              "zh-CN": "手柄"
            }
          },
          "keyboard-mouse": {
            "description": {
              "en": "Use keyboard movement and mouse controls.",
              "zh-CN": "使用键盘移动与鼠标操作。"
            },
            "label": {
              "en": "Keyboard and mouse",
              "zh-CN": "键盘鼠标"
            }
          },
          "touch": {
            "description": {
              "en": "Use on-screen movement and action controls.",
              "zh-CN": "使用屏幕上的移动与动作控件。"
            },
            "label": {
              "en": "Touch",
              "zh-CN": "触控"
            }
          }
        }
      },
      "lang": {
        "items": {
          "pattern": "^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$",
          "type": "string"
        },
        "minItems": 1,
        "type": "array",
        "uniqueItems": true
      },
      "look": {
        "default": "none",
        "enum": [
          "none",
          "low-poly",
          "cartoon",
          "anime",
          "pixel",
          "neon"
        ],
        "type": "string",
        "x-labels": {
          "anime": {
            "description": {
              "zh-CN": "二维横版动画绘画与三维赛璐璐体积，冷紫阴影、细致轮廓与明亮天空。"
            },
            "label": {
              "zh-CN": "二次元"
            }
          },
          "cartoon": {
            "description": {
              "zh-CN": "二维平涂插画与三维赛璐璐描边共用夸张造型、两三个色阶与暖深色轮廓。"
            },
            "label": {
              "zh-CN": "卡通"
            }
          },
          "low-poly": {
            "description": {
              "zh-CN": "简洁厚实的造型、可见切面与玩具般明亮的材质色；柔和接触阴影，清晰的游戏区域。"
            },
            "label": {
              "zh-CN": "低模"
            }
          },
          "neon": {
            "description": {
              "zh-CN": "暗色背景上的发光细线、网格与明亮粒子；光晕不掩盖轮廓。"
            },
            "label": {
              "zh-CN": "霓虹"
            }
          },
          "pixel": {
            "description": {
              "zh-CN": "严格像素网格、阶梯色阶；横版视差与俯视瓦片地图直接由视角选择。"
            },
            "label": {
              "zh-CN": "像素"
            }
          }
        }
      },
      "music": {
        "enum": [
          "chiptune",
          "orchestral",
          "electronic",
          "ambient",
          "folk",
          "rock"
        ],
        "type": "string",
        "x-labels": {
          "ambient": {
            "description": {
              "en": "Slow textures that support the scene.",
              "zh-CN": "以缓慢的音色层次烘托场景。"
            },
            "label": {
              "en": "Ambient",
              "zh-CN": "氛围音乐"
            }
          },
          "chiptune": {
            "description": {
              "en": "Retro synthesized tones and short melodic loops.",
              "zh-CN": "复古合成音色与短旋律循环。"
            },
            "label": {
              "en": "Chiptune",
              "zh-CN": "芯片音乐"
            }
          },
          "electronic": {
            "description": {
              "en": "Synthesizers and electronic rhythms.",
              "zh-CN": "合成器音色与电子节奏。"
            },
            "label": {
              "en": "Electronic",
              "zh-CN": "电子乐"
            }
          },
          "folk": {
            "description": {
              "en": "Acoustic instruments and traditional melodies.",
              "zh-CN": "原声乐器与传统旋律。"
            },
            "label": {
              "en": "Folk",
              "zh-CN": "民谣"
            }
          },
          "orchestral": {
            "description": {
              "en": "Strings, brass and orchestral percussion.",
              "zh-CN": "弦乐、铜管与管弦打击乐。"
            },
            "label": {
              "en": "Orchestral",
              "zh-CN": "管弦乐"
            }
          },
          "rock": {
            "description": {
              "en": "Guitars, bass and driving drums.",
              "zh-CN": "吉他、贝斯与有力的鼓点。"
            },
            "label": {
              "en": "Rock",
              "zh-CN": "摇滚"
            }
          }
        }
      },
      "platform": {
        "enum": [
          "phone-portrait",
          "phone-landscape",
          "desktop",
          "multi"
        ],
        "type": "string",
        "x-labels": {
          "desktop": {
            "description": {
              "en": "A desktop screen with keyboard and mouse by default.",
              "zh-CN": "桌面画面，默认键盘鼠标。"
            },
            "label": {
              "en": "Desktop",
              "zh-CN": "桌面"
            }
          },
          "multi": {
            "description": {
              "en": "Adapt to different screens; default to keyboard and mouse.",
              "zh-CN": "适应不同屏幕，默认键盘鼠标。"
            },
            "label": {
              "en": "Multiple platforms",
              "zh-CN": "多平台"
            }
          },
          "phone-landscape": {
            "description": {
              "en": "A wide mobile screen with touch by default.",
              "zh-CN": "横向手机画面，默认触控。"
            },
            "label": {
              "en": "Phone landscape",
              "zh-CN": "手机横屏"
            }
          },
          "phone-portrait": {
            "description": {
              "en": "A tall mobile screen with touch by default.",
              "zh-CN": "纵向手机画面，默认触控。"
            },
            "label": {
              "en": "Phone portrait",
              "zh-CN": "手机竖屏"
            }
          }
        }
      },
      "players": {
        "enum": [
          "single",
          "local-multiplayer",
          "online-lockstep"
        ],
        "type": "string",
        "x-labels": {
          "local-multiplayer": {
            "description": {
              "en": "Two players share one device.",
              "zh-CN": "两名玩家共用一台设备。"
            },
            "label": {
              "en": "Local multiplayer",
              "zh-CN": "本地多人"
            }
          },
          "online-lockstep": {
            "description": {
              "en": "Players join a deterministic lockstep room.",
              "zh-CN": "玩家加入确定性锁步同步房间。"
            },
            "label": {
              "en": "Online multiplayer",
              "zh-CN": "联网多人"
            }
          },
          "single": {
            "description": {
              "en": "One locally controlled player.",
              "zh-CN": "一名本地控制的玩家。"
            },
            "label": {
              "en": "Single player",
              "zh-CN": "单人"
            }
          }
        }
      },
      "ui": {
        "enum": [
          "default",
          "anime",
          "candy",
          "cartoon",
          "fantasy",
          "neon",
          "pixel"
        ],
        "type": "string",
        "x-labels": {
          "anime": {
            "description": {
              "en": "Dark translucent glass, soft corners and clean sans type.",
              "zh-CN": "深色半透明玻璃、柔和圆角与简洁无衬线字体。"
            },
            "label": {
              "en": "Anime",
              "zh-CN": "二次元"
            }
          },
          "candy": {
            "description": {
              "en": "Glossy toy-plastic pills with a deep lip, a yellow pill for the current choice and fat rounded lettering.",
              "zh-CN": "带厚底边的光泽玩具塑料药丸按钮、黄色药丸标示当前项与圆胖字体。"
            },
            "label": {
              "en": "Candy",
              "zh-CN": "糖果"
            }
          },
          "cartoon": {
            "description": {
              "en": "Cream panels under an orange header, thick outlines round glossy coloured buttons and chunky capitals.",
              "zh-CN": "橙色标题栏下的奶油色面板、粗描边的光泽彩色按钮与粗壮大写字。"
            },
            "label": {
              "en": "Cartoon",
              "zh-CN": "卡通"
            }
          },
          "default": {
            "description": {
              "en": "The engine core UI with its built-in components.",
              "zh-CN": "引擎核心界面及其内置组件。"
            },
            "label": {
              "en": "Core default",
              "zh-CN": "核心默认"
            }
          },
          "fantasy": {
            "description": {
              "en": "Bevelled wood, round corners and a classic serif.",
              "zh-CN": "带倒角的木质面板、圆角与经典衬线字体。"
            },
            "label": {
              "en": "Fantasy",
              "zh-CN": "奇幻"
            }
          },
          "neon": {
            "description": {
              "en": "Glowing line frames on black, wide technical capitals and a lit underline.",
              "zh-CN": "黑底发光线框、宽体技术大写字与发光下划线。"
            },
            "label": {
              "en": "Neon",
              "zh-CN": "霓虹"
            }
          },
          "pixel": {
            "description": {
              "en": "Carved wood frames around parchment, a sword cursor, a pixel face and stepped motion.",
              "zh-CN": "羊皮纸外的雕木像素框、剑形光标、像素字体与逐帧动效。"
            },
            "label": {
              "en": "Pixel",
              "zh-CN": "像素"
            }
          }
        }
      },
      "variant": {
        "description": "One of the look's variants (the document's compat.looks[look].variants).",
        "pattern": "^[a-z0-9]+(-[a-z0-9]+)*$",
        "type": "string"
      },
      "view": {
        "enum": [
          "side-2d",
          "top-down-2d",
          "isometric-2.5d",
          "third-person-3d",
          "first-person-3d"
        ],
        "type": "string",
        "x-labels": {
          "first-person-3d": {
            "description": {
              "en": "Look through the controlled character's eyes.",
              "zh-CN": "通过受控角色的双眼观察世界。"
            },
            "label": {
              "en": "3D first person",
              "zh-CN": "3D 第一人称"
            }
          },
          "isometric-2.5d": {
            "description": {
              "en": "View a 3D world from a fixed angled camera.",
              "zh-CN": "通过固定斜角镜头观察三维世界。"
            },
            "label": {
              "en": "Isometric",
              "zh-CN": "等距 2.5D"
            }
          },
          "side-2d": {
            "description": {
              "en": "See movement and jumps from the side.",
              "zh-CN": "从侧面观察移动与跳跃。"
            },
            "label": {
              "en": "2D side view",
              "zh-CN": "2D 横版"
            }
          },
          "third-person-3d": {
            "description": {
              "en": "Follow the character from an outside camera.",
              "zh-CN": "通过角色外部的镜头跟随角色。"
            },
            "label": {
              "en": "3D third person",
              "zh-CN": "3D 第三人称"
            }
          },
          "top-down-2d": {
            "description": {
              "en": "See a flat playfield from above.",
              "zh-CN": "从上方观察平面的游戏场地。"
            },
            "label": {
              "en": "2D top-down",
              "zh-CN": "2D 俯视"
            }
          }
        }
      }
    },
    "required": [
      "form",
      "genre",
      "ui",
      "platform",
      "input",
      "players",
      "lang",
      "music"
    ],
    "type": "object"
  }
}
```
