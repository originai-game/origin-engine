import { file } from '@origingame/engine/author';
// Converted from Effekseer by og vfx import.
// effekseer: node 1 "グロー画像": a mesh's colour over its life: its brightest kept, alpha over life kept
// effekseer: node 2.0 "広がりリングギザギザ": ring 2 instances: the first 4 drawn
// effekseer: node 2.0 "広がりリングギザギザ": nested generation: 10 instances above its generator folded into one emitter
// effekseer: node 2.1 "広がりリング外": ring 10 instances: the first 4 drawn
// effekseer: node 2.1 "広がりリング外": a ring whose thickness changes over its life: its middle thickness kept
// effekseer: node 3.0 "中心からの光": a child of an instanced parent: its motion drawn up the world's y
// effekseer: node 4.0 "中心からの光余韻": a child of an instanced parent: its motion drawn up the world's y
// effekseer: node 5 "余韻ギザリング": ring 5 instances: the first 4 drawn
// effekseer: node 6 "広がりリング外": a ring whose thickness changes over its life: its middle thickness kept
export default file.vfx({
  "elements": [
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n0.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "quad"
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n1.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              10.0
            ],
            [
              0.0781,
              15.2241
            ],
            [
              0.1719,
              20.0247
            ],
            [
              0.2656,
              23.4507
            ],
            [
              0.3594,
              25.7425
            ],
            [
              0.5156,
              27.6949
            ],
            [
              0.8594,
              28.7388
            ],
            [
              1.0,
              30.0
            ]
          ]
        },
        "color": [
          0.8774,
          0.6593,
          0.3313,
          0.6333
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0,
      "rotate": [
        0.0,
        0.0,
        -90.0
      ],
      "life": 1.3333
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "quad"
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n1.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              10.0
            ],
            [
              0.0781,
              15.2241
            ],
            [
              0.1719,
              20.0247
            ],
            [
              0.2656,
              23.4507
            ],
            [
              0.3594,
              25.7425
            ],
            [
              0.5156,
              27.6949
            ],
            [
              0.8594,
              28.7388
            ],
            [
              1.0,
              30.0
            ]
          ]
        },
        "color": [
          0.8774,
          0.6593,
          0.3313,
          0.6333
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0017,
      "rotate": [
        0.0,
        0.0,
        90.0
      ],
      "life": 1.3333
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.5,
            "band": 1.0,
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.0
              ],
              [
                1.0,
                0.2259,
                0.2275,
                0.5938
              ],
              [
                1.0,
                1.0,
                1.0,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n2-0.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              1.0
            ],
            [
              0.1406,
              2.0644
            ],
            [
              0.2344,
              2.6913
            ],
            [
              0.3281,
              3.1889
            ],
            [
              0.4219,
              3.5435
            ],
            [
              0.5156,
              3.7652
            ],
            [
              0.6094,
              3.8793
            ],
            [
              1.0,
              4.0
            ]
          ]
        },
        "color": [
          2.0,
          2.0,
          2.0,
          1.0
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0,
      "life": 0.5
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.8907,
            "band": 0.5,
            "colors": [
              [
                0.987,
                0.6407,
                0.6407,
                0.0
              ],
              [
                1.0,
                0.2465,
                0.2465,
                0.5479
              ],
              [
                0.987,
                0.6407,
                0.6407,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n2-1.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.0
            ],
            [
              0.0938,
              2.6402
            ],
            [
              0.1875,
              3.1354
            ],
            [
              0.2812,
              3.5015
            ],
            [
              0.3906,
              3.7893
            ],
            [
              0.4844,
              3.9385
            ],
            [
              0.5938,
              4.0276
            ],
            [
              1.0,
              4.1
            ]
          ]
        },
        "color": [
          10.0,
          10.0,
          10.0,
          1.0
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0,
      "life": 0.5
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n3-0.parent"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n4-0.parent"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.5,
            "band": 1.0,
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.0
              ],
              [
                1.0,
                0.0,
                0.0,
                0.1406
              ],
              [
                1.0,
                1.0,
                1.0,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n5.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.0
            ],
            [
              0.1406,
              4.7028
            ],
            [
              0.2188,
              6.0417
            ],
            [
              0.3125,
              7.3222
            ],
            [
              0.3906,
              8.0892
            ],
            [
              0.5312,
              8.8598
            ],
            [
              0.8594,
              9.3491
            ],
            [
              1.0,
              10.0
            ]
          ]
        },
        "color": [
          5.0,
          5.0,
          5.0,
          1.0
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0,
      "rotate": [
        0.0,
        0.0,
        60.0
      ],
      "life": 0.8333
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.8907,
            "band": 0.5,
            "colors": [
              [
                0.9654,
                0.2249,
                0.2249,
                0.0
              ],
              [
                1.0,
                0.1557,
                0.1557,
                0.1488
              ],
              [
                0.9654,
                0.2249,
                0.2249,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-tktk01/Blow5/n6.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              4.0
            ],
            [
              0.0781,
              5.5937
            ],
            [
              0.1562,
              6.8412
            ],
            [
              0.25,
              7.9356
            ],
            [
              0.3438,
              8.6601
            ],
            [
              0.5,
              9.2601
            ],
            [
              0.8594,
              9.6664
            ],
            [
              1.0,
              10.25
            ]
          ]
        },
        "color": [
          1.0,
          1.0,
          1.0,
          1.0
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0,
      "life": 1.0
    },
    {
      "node": {
        "kind": "light",
        "color": [
          1.0,
          0.8613,
          0.6526
        ],
        "intensity": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              8.0
            ],
            [
              1.0,
              0.0
            ]
          ]
        },
        "distance": 12.0
      },
      "at": 0.0,
      "life": 0.3
    },
    {
      "node": {
        "kind": "shake",
        "trauma": 0.4
      },
      "at": 0.0
    }
  ],
  "duration": 1.7748,
  "events": [
    {
      "name": "impact",
      "time": 0.0
    }
  ]
});
