import { file } from '@origingame/engine/author';
// Converted from Effekseer by og vfx import.
// effekseer: node 0.1.0.0.0.0.0 "SparkTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.1.0.0.0.0.0 "SparkTracker": nested generation: 24 instances above its generator folded into one emitter
// effekseer: node 0.1.0.1.1 "Wind_RingPolygon": ring 2 instances: the first 4 drawn
// effekseer: node 0.1.0.1.1 "Wind_RingPolygon": nested generation: 8 instances above its generator folded into one emitter
// effekseer: node 0.1.0.1.1 "Wind_RingPolygon": a ring whose height changes over its life: its middle height kept
// effekseer: node 0.1.0.1.4 "Light": a child of an instanced parent: its motion drawn up the world's y
// effekseer: node 0.1.0.2.0.0.0 "WindTracker": nested generation: 8 instances above its generator folded into one emitter
// effekseer: node 0.2.0.0 "SmokeVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.2.0.1 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.2.0.1 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.2.0.2 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.2.0.2 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.2.0.3.0.0 "SparkTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.2.0.3.0.0 "SparkTracker": nested generation: 78 instances above its generator folded into one emitter
// effekseer: node 0.2.0.4 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.2.0.4 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.2.0.5 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.2.0.5 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.3.0.0 "SmokeVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.3.0.1 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.3.0.1 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.3.0.2 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.3.0.2 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.3.0.3.0.0 "SparkTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.3.0.3.0.0 "SparkTracker": nested generation: 78 instances above its generator folded into one emitter
// effekseer: node 0.3.0.4 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.3.0.4 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.3.0.5 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.3.0.5 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.4.0.0 "SmokeVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.4.0.1 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.4.0.1 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.4.0.2 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.4.0.2 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.4.0.3.0.0 "SparkTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.4.0.3.0.0 "SparkTracker": nested generation: 156 instances above its generator folded into one emitter
// effekseer: node 0.4.0.4 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.4.0.4 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.4.0.5 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.4.0.5 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.5.0.0 "SmokeVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.5.0.1 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.5.0.1 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.5.0.2 "FireVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.5.0.2 "FireVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.5.0.3.0.0 "SparkTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.5.0.3.0.0 "SparkTracker": nested generation: 156 instances above its generator folded into one emitter
// effekseer: node 0.5.0.4 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.5.0.4 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.5.0.5 "EmberVariation": nested generation: 13 instances above its generator folded into one emitter
// effekseer: node 0.5.0.5 "EmberVariation": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.6.0.0.0.0.0 "SparkTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.6.0.0.0.0.0 "SparkTracker": nested generation: 24 instances above its generator folded into one emitter
// effekseer: node 0.6.0.1.1 "Wind_RingPolygon": ring 2 instances: the first 4 drawn
// effekseer: node 0.6.0.1.1 "Wind_RingPolygon": nested generation: 8 instances above its generator folded into one emitter
// effekseer: node 0.6.0.1.1 "Wind_RingPolygon": a ring whose height changes over its life: its middle height kept
// effekseer: node 0.6.0.2.0.0.0 "WindTracker": nested generation: 8 instances above its generator folded into one emitter
// effekseer: node 0.6.1.0.0.0.0 "WindTracker": nested generation: 41 instances above its generator folded into one emitter
// effekseer: node 0.6.1.1 "Charge": ring unlimited instances: the first 4 drawn
// effekseer: node 0.6.1.1 "Charge": a ring whose height changes over its life: its middle height kept
// effekseer: node 0.6.1.2.1 "Burst1": nested generation: 3 instances above its generator folded into one emitter
// effekseer: node 0.6.1.2.1 "Burst1": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.6.1.2.2 "Burst2": nested generation: 3 instances above its generator folded into one emitter
// effekseer: node 0.6.1.2.2 "Burst2": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.6.1.2.3 "Burst3": nested generation: 3 instances above its generator folded into one emitter
// effekseer: node 0.6.1.2.3 "Burst3": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.6.1.2.4 "Fire_Variation1": nested generation: 3 instances above its generator folded into one emitter
// effekseer: node 0.6.1.2.4 "Fire_Variation1": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.6.1.2.5 "Fire_Variation1": nested generation: 3 instances above its generator folded into one emitter
// effekseer: node 0.6.1.2.5 "Fire_Variation1": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.6.1.2.6 "Fire_Variation1": nested generation: 3 instances above its generator folded into one emitter
// effekseer: node 0.6.1.2.6 "Fire_Variation1": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.6.1.2.7 "Fire_Variation1": nested generation: 3 instances above its generator folded into one emitter
// effekseer: node 0.6.1.2.7 "Fire_Variation1": a fixed sprite turned at random: its mean plane drawn
// effekseer: node 0.7.0.0 "Wind": ring 6 instances: the first 4 drawn
// effekseer: node 0.7.0.0 "Wind": nested generation: 25 instances above its generator folded into one emitter
// effekseer: node 0.7.0.4.0 "Smoke": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.7.0.4.0 "Smoke": nested generation: 25 instances above its generator folded into one emitter
// effekseer: node 0.7.0.4.1 "Wind_Sprite": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.7.0.4.1 "Wind_Sprite": nested generation: 25 instances above its generator folded into one emitter
// effekseer: node 0.7.0.4.2 "Wind": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.7.0.4.2 "Wind": ring 72 instances: the first 4 drawn
// effekseer: node 0.7.0.4.2 "Wind": nested generation: 25 instances above its generator folded into one emitter
// effekseer: node 0.7.0.4.3.0.0.0 "WindTracker": nested generation: 25 instances above its generator folded into one emitter
// effekseer: node 0.7.0.4.4.0.0.0 "WindTracker": a moving ancestor: its descendants are placed where it starts
// effekseer: node 0.7.0.4.4.0.0.0 "WindTracker": nested generation: 225 instances above its generator folded into one emitter
// effekseer: node 0.7.0.4.5 "Blur": nested generation: 25 instances above its generator folded into one emitter
// effekseer: more than 64 elements: the last 17 left out
export default file.vfx({
  "elements": [
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": {
            "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/model-LongSword_Blade"
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-0-0.effect"
        },
        "scale": 0.1,
        "color": [
          0.7012,
          0.6121,
          0.586,
          1.0
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.0,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "life": 15.0
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": {
            "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/model-LongSword_Handle"
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-0-1.effect"
        },
        "scale": 0.1,
        "color": [
          0.0846,
          0.0677,
          0.0582,
          1.0
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.0,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "life": 15.0
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-0-0-0-0.effect"
        },
        "width": [
          0.0,
          0.0
        ],
        "lifetime": 0.0333,
        "color": [
          1.0,
          0.9574,
          0.9075,
          0.6667
        ]
      },
      "at": 0.75,
      "offset": [
        0.9512,
        1.8827,
        4.1754
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "velocity": [
        1.2243,
        -2.2104,
        3.8298
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-1-0.emitter"
        }
      },
      "at": 0.3,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "until": 6.3333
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
              0.0,
              0.7469
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-1-1.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.0
            ],
            [
              0.2344,
              1.8212
            ],
            [
              0.4688,
              1.5648
            ],
            [
              0.7188,
              1.2173
            ],
            [
              1.0,
              0.75
            ]
          ]
        },
        "color": [
          1.0,
          1.0,
          1.0,
          1.0
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.3,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        117.6387,
        -8.4356,
        164.35
      ],
      "life": 1.1667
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
              0.0,
              0.7469
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-1-1.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              2.0
            ],
            [
              0.2344,
              1.8212
            ],
            [
              0.4688,
              1.5648
            ],
            [
              0.7188,
              1.2173
            ],
            [
              1.0,
              0.75
            ]
          ]
        },
        "color": [
          1.0,
          1.0,
          1.0,
          1.0
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.3667,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        117.6387,
        -8.4356,
        164.35
      ],
      "life": 1.1667
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-1-2.emitter"
        }
      },
      "at": 0.3,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ],
      "until": 6.3333
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-1-3.emitter"
        }
      },
      "at": 0.3,
      "offset": [
        1.905,
        3.6,
        0.591
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "until": 6.3333
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-1-4.parent"
        }
      },
      "at": 0.3,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "until": 6.3333
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-1-0-2-0-0-0.effect"
        },
        "width": [
          2.0,
          0.5
        ],
        "lifetime": 0.3,
        "color": [
          0.9828,
          0.949,
          1.0,
          0.1756
        ],
        "orbit": [
          1.8028,
          2.5
        ]
      },
      "at": 0.3667,
      "offset": [
        0.8506,
        3.6123,
        0.8393
      ],
      "rotate": [
        117.6387,
        -8.4356,
        -105.6499
      ],
      "velocity": [
        0.1211,
        10.0422,
        4.3196
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2.effect"
        },
        "width": [
          8.0,
          2.0
        ],
        "lifetime": 0.2167,
        "color": [
          1.0,
          1.0,
          1.0,
          0.502
        ]
      },
      "at": 2.1167,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "life": 0.2
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2-0-0.parent"
        }
      },
      "at": 2.1167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2-0-1.emitter"
        }
      },
      "at": 2.1167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2-0-2.emitter"
        }
      },
      "at": 2.3167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        57.2821
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2-0-3-0-0.effect"
        },
        "width": [
          0.0,
          0.0
        ],
        "lifetime": 0.0333,
        "color": [
          1.0,
          0.9574,
          0.9075,
          0.6667
        ]
      },
      "at": 2.5667,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        141.2446
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2-0-4.parent"
        }
      },
      "at": 2.1167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2-0-5.parent"
        }
      },
      "at": 2.1167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-2-1.emitter"
        }
      },
      "at": 2.1167,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3.effect"
        },
        "width": [
          8.0,
          2.0
        ],
        "lifetime": 0.2167,
        "color": [
          1.0,
          1.0,
          1.0,
          0.502
        ]
      },
      "at": 3.0,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "life": 0.2
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3-0-0.parent"
        }
      },
      "at": 3.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3-0-1.emitter"
        }
      },
      "at": 3.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3-0-2.emitter"
        }
      },
      "at": 3.2,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        57.2821
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3-0-3-0-0.effect"
        },
        "width": [
          0.0,
          0.0
        ],
        "lifetime": 0.0333,
        "color": [
          1.0,
          0.9574,
          0.9075,
          0.6667
        ]
      },
      "at": 3.45,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        141.2446
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3-0-4.parent"
        }
      },
      "at": 3.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3-0-5.parent"
        }
      },
      "at": 3.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-3-1.emitter"
        }
      },
      "at": 3.0,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4.effect"
        },
        "width": [
          8.0,
          2.0
        ],
        "lifetime": 0.2167,
        "color": [
          1.0,
          1.0,
          1.0,
          0.502
        ]
      },
      "at": 4.0,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "life": 0.2
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4-0-0.parent"
        }
      },
      "at": 4.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4-0-1.emitter"
        }
      },
      "at": 4.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4-0-2.emitter"
        }
      },
      "at": 4.2,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        57.2821
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4-0-3-0-0.effect"
        },
        "width": [
          0.0,
          0.0
        ],
        "lifetime": 0.0333,
        "color": [
          1.0,
          0.9574,
          0.9075,
          0.6667
        ]
      },
      "at": 4.45,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        121.2446
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4-0-4.parent"
        }
      },
      "at": 4.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4-0-5.parent"
        }
      },
      "at": 4.0,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-4-1.emitter"
        }
      },
      "at": 4.0,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5.effect"
        },
        "width": [
          8.0,
          2.0
        ],
        "lifetime": 0.2167,
        "color": [
          1.0,
          1.0,
          1.0,
          0.502
        ]
      },
      "at": 4.5167,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "life": 0.2
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-0-0.parent"
        }
      },
      "at": 4.5167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-0-1.emitter"
        }
      },
      "at": 4.5167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-0-2.emitter"
        }
      },
      "at": 4.7167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        57.2821
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-0-3-0-0.effect"
        },
        "width": [
          0.0,
          0.0
        ],
        "lifetime": 0.0333,
        "color": [
          1.0,
          0.9574,
          0.9075,
          0.6667
        ]
      },
      "at": 4.9667,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        0.0,
        -72.2715,
        61.1999
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-0-4.parent"
        }
      },
      "at": 4.5167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-0-5.parent"
        }
      },
      "at": 4.5167,
      "offset": [
        -2.9885,
        8.5073,
        4.9877
      ],
      "rotate": [
        29.992,
        15.4764,
        22.2083
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-5-1.emitter"
        }
      },
      "at": 4.5167,
      "offset": [
        1.1736,
        10.6105,
        4.871
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ]
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-0-0-0-0.effect"
        },
        "width": [
          0.0,
          0.0
        ],
        "lifetime": 0.0333,
        "color": [
          1.0,
          0.9574,
          0.9075,
          0.6667
        ]
      },
      "at": 6.0833,
      "offset": [
        0.9512,
        1.8827,
        4.1754
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "velocity": [
        1.2243,
        -2.2104,
        3.8298
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-1-0.emitter"
        }
      },
      "at": 5.6333,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "until": 8.3333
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
              0.0,
              2.6868
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-1-1.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              0.5
            ],
            [
              0.2344,
              0.4714
            ],
            [
              0.4688,
              0.4304
            ],
            [
              0.7188,
              0.3748
            ],
            [
              1.0,
              0.3
            ]
          ]
        },
        "color": [
          1.0,
          1.0,
          1.0,
          1.0
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 5.6333,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        117.6387,
        -8.4356,
        164.35
      ],
      "life": 1.1667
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
              0.0,
              2.6868
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-1-1.effect"
        },
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              0.5
            ],
            [
              0.2344,
              0.4714
            ],
            [
              0.4688,
              0.4304
            ],
            [
              0.7188,
              0.3748
            ],
            [
              1.0,
              0.3
            ]
          ]
        },
        "color": [
          1.0,
          1.0,
          1.0,
          1.0
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 5.7,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        117.6387,
        -8.4356,
        164.35
      ],
      "life": 1.1667
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-1-2.emitter"
        }
      },
      "at": 5.6333,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ],
      "until": 8.3333
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-1-3.emitter"
        }
      },
      "at": 5.6333,
      "offset": [
        1.905,
        3.6,
        0.591
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ],
      "until": 8.3333
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-1-4.emitter"
        }
      },
      "at": 5.6333,
      "offset": [
        0.0,
        3.6,
        1.2
      ],
      "rotate": [
        -150.008,
        -15.4764,
        8.7554
      ],
      "until": 8.3333
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-0-2-0-0-0.effect"
        },
        "width": [
          2.0,
          0.5
        ],
        "lifetime": 0.3,
        "color": [
          0.9828,
          0.949,
          1.0,
          0.1756
        ],
        "orbit": [
          2.1213,
          2.5
        ]
      },
      "at": 5.7,
      "offset": [
        1.278,
        3.6315,
        0.6659
      ],
      "rotate": [
        117.6387,
        -8.4356,
        -105.6499
      ],
      "velocity": [
        -0.6105,
        10.3313,
        4.0015
      ],
      "life": 0.8167
    },
    {
      "node": {
        "kind": "trail",
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-0-0-0-0.effect"
        },
        "width": [
          8.0,
          2.0
        ],
        "lifetime": 0.3333,
        "color": [
          1.0,
          1.0,
          1.0,
          0.2188
        ],
        "orbit": [
          20.3647,
          2.5
        ]
      },
      "at": 6.15,
      "offset": [
        11.4232,
        1.0054,
        -0.269
      ],
      "rotate": [
        -62.3613,
        8.4356,
        -74.35
      ],
      "velocity": [
        -38.3554,
        -62.5794,
        31.3493
      ],
      "life": 0.4833
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "height": [
              -1.1613,
              0.0
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.0314
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.3765
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-1.effect"
        },
        "faceCamera": true,
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              12.8
            ],
            [
              1.0,
              7.04
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          120.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.4252
        ],
        "look": {"kind": "emissive"}
      },
      "at": 6.0833,
      "offset": [
        0.2641,
        5.1774,
        2.026
      ],
      "rotate": [
        -62.3613,
        8.4356,
        -6.85
      ],
      "life": 0.6
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "height": [
              -1.1613,
              0.0
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.0314
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.3765
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-1.effect"
        },
        "faceCamera": true,
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              12.8
            ],
            [
              1.0,
              7.04
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          120.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.4252
        ],
        "look": {"kind": "emissive"}
      },
      "at": 6.1333,
      "offset": [
        0.2641,
        5.1774,
        2.026
      ],
      "rotate": [
        -62.3613,
        8.4356,
        8.15
      ],
      "life": 0.6
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "height": [
              -1.1613,
              0.0
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.0314
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.3765
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-1.effect"
        },
        "faceCamera": true,
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              12.8
            ],
            [
              1.0,
              7.04
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          120.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.4252
        ],
        "look": {"kind": "emissive"}
      },
      "at": 6.1833,
      "offset": [
        0.2641,
        5.1774,
        2.026
      ],
      "rotate": [
        -62.3613,
        8.4356,
        23.15
      ],
      "life": 0.6
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "height": [
              -1.1613,
              0.0
            ],
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.0314
              ],
              [
                1.0,
                1.0,
                1.0,
                0.251
              ],
              [
                1.0,
                1.0,
                1.0,
                0.3765
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-1.effect"
        },
        "faceCamera": true,
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              12.8
            ],
            [
              1.0,
              7.04
            ]
          ]
        },
        "spin": [
          0.0,
          0.0,
          120.0
        ],
        "color": [
          1.0,
          1.0,
          1.0,
          0.4252
        ],
        "look": {"kind": "emissive"}
      },
      "at": 6.2333,
      "offset": [
        0.2641,
        5.1774,
        2.026
      ],
      "rotate": [
        -62.3613,
        8.4356,
        38.15
      ],
      "life": 0.6
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-0.emitter"
        }
      },
      "at": 9.0,
      "offset": [
        0.2641,
        5.1774,
        2.026
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-1.emitter"
        }
      },
      "at": 9.0833,
      "offset": [
        9.6527,
        61.261,
        31.394
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-2.emitter"
        }
      },
      "at": 9.0,
      "offset": [
        6.1319,
        40.2296,
        20.381
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-3.emitter"
        }
      },
      "at": 9.0333,
      "offset": [
        2.6112,
        19.1983,
        9.368
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-4.emitter"
        }
      },
      "at": 9.0,
      "offset": [
        9.6527,
        61.261,
        31.394
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-5.emitter"
        }
      },
      "at": 9.0,
      "offset": [
        9.6527,
        61.261,
        31.394
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-6.emitter"
        }
      },
      "at": 9.0,
      "offset": [
        9.6527,
        61.261,
        31.394
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-7.emitter"
        }
      },
      "at": 9.0,
      "offset": [
        9.6527,
        61.261,
        31.394
      ],
      "rotate": [
        29.992,
        15.4764,
        -8.7554
      ]
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-pierre02/Sword_Storm/n0-6-1-2-8.parent"
        }
      },
      "at": 9.0,
      "offset": [
        0.2641,
        5.1774,
        2.026
      ],
      "rotate": [
        -62.3613,
        8.4356,
        15.65
      ]
    }
  ],
  "duration": 12.0,
  "looping": true
});
