import { file } from '@origingame/engine/author';
// Converted from Effekseer by og vfx import.
// effekseer: node 0.0.0.4.0.0 "WindTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.0.0.4.0.0 "WindTracker": nested generation: 15 instances above its generator folded into one emitter
// effekseer: node 0.0.1.1 "Debris": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.0.1.5 "Wind": ring 15 instances: the first 4 drawn
// effekseer: node 0.0.1.12 "Burst": a fixed sprite turned at random: its mean plane drawn
export default file.vfx({
  "elements": [
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-0.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-1.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-2.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-3.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-4-0-0.effect"
        },
        "width": [
          3.75,
          0.9375
        ],
        "lifetime": 0.3333,
        "color": [
          0.8751,
          0.7519,
          1.0,
          0.2188
        ],
        "orbit": [
          5.3033,
          2.5
        ]
      },
      "at": 0.0667,
      "offset": [
        3.75,
        0.0,
        0.0
      ],
      "rotate": [
        0.0,
        0.0,
        -90.0
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-5.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-6.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-7.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-8.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-0-9.emitter"
        }
      },
      "at": 0.0
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-0.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-1.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-2.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-3.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-4.emitter"
        }
      },
      "at": 2.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 1.0,
            "band": 0.5,
            "height": [
              -0.375,
              0.375
            ],
            "colors": [
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.502
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-5.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.5
            ],
            [
              1.0,
              9.0
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          720.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.6
        ],
        "look": {"kind": "emissive"}
      },
      "at": 2.0833,
      "rotate": [
        90.0,
        0.0,
        0.0
      ],
      "life": 0.3333
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 1.0,
            "band": 0.5,
            "height": [
              -0.375,
              0.375
            ],
            "colors": [
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.502
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-5.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.5
            ],
            [
              1.0,
              9.0
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          720.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.6
        ],
        "look": {"kind": "emissive"}
      },
      "at": 2.1,
      "rotate": [
        -90.0,
        0.0,
        -180.0
      ],
      "life": 0.3333
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 1.0,
            "band": 0.5,
            "height": [
              -0.375,
              0.375
            ],
            "colors": [
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.502
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-5.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.5
            ],
            [
              1.0,
              9.0
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          720.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.6
        ],
        "look": {"kind": "emissive"}
      },
      "at": 2.1167,
      "rotate": [
        90.0,
        0.0,
        0.0
      ],
      "life": 0.3333
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 1.0,
            "band": 0.5,
            "height": [
              -0.375,
              0.375
            ],
            "colors": [
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.502
              ],
              [
                0.7519,
                0.5356,
                1.0,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-5.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.5
            ],
            [
              1.0,
              9.0
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          720.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.6
        ],
        "look": {"kind": "emissive"}
      },
      "at": 2.1333,
      "rotate": [
        -90.0,
        0.0,
        -180.0
      ],
      "life": 0.3333
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-6.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-7.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-8.emitter"
        }
      },
      "at": 2.1
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-9.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-10.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-10-0.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-11.emitter"
        }
      },
      "at": 2.1667
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-12.emitter"
        }
      },
      "at": 2.0833,
      "offset": [
        0.0,
        2.5,
        0.0
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-13.emitter"
        }
      },
      "at": 2.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre01/PhantasmMeteor_Single/n0-0-1-14.emitter"
        }
      },
      "at": 2.0833
    }
  ],
  "duration": 3.6117,
  "events": [
    {
      "name": "impact",
      "time": 2.0833
    }
  ]
});
