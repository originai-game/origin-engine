import { file } from '@origingame/engine/author';
// Converted from Effekseer by og vfx import.
// effekseer: node 4 "Water": ring 10 instances: the first 4 drawn
export default file.vfx({
  "elements": [
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "colors": [
              [
                1.0,
                1.0,
                1.0,
                0.0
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
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n0.effect"
        },
        "faceCamera": true,
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              1.4
            ],
            [
              1.0,
              1.8
            ]
          ]
        },
        "color": [
          1.0,
          1.0,
          1.0,
          1.0
        ],
        "look": {"kind": "subtract"}
      },
      "at": 0.05,
      "life": 0.25
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.6111,
            "band": 0.5,
            "colors": [
              [
                0.5234,
                0.5356,
                1.0,
                0.0
              ],
              [
                0.5234,
                0.5356,
                1.0,
                0.3765
              ],
              [
                0.5234,
                0.5356,
                1.0,
                0.0
              ]
            ]
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n1.effect"
        },
        "faceCamera": true,
        "scale": {
          "kind": "curve",
          "keys": [
            [
              0.0,
              3.24
            ],
            [
              1.0,
              0.0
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
      "life": 0.1667
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n2.emitter"
        }
      },
      "at": 0.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n3.emitter"
        }
      },
      "at": 0.05
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "start": 180.0,
            "length": 180.0,
            "colors": [
              [
                0.0478,
                0.2195,
                1.0,
                0.0
              ],
              [
                0.2195,
                0.2195,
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
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n4.effect"
        },
        "faceCamera": true,
        "scale": 2.0,
        "color": [
          1.0,
          1.0,
          1.0,
          0.75
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0167,
      "life": 0.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "start": 180.0,
            "length": 180.0,
            "colors": [
              [
                0.0478,
                0.2195,
                1.0,
                0.0
              ],
              [
                0.2195,
                0.2195,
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
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n4.effect"
        },
        "faceCamera": true,
        "scale": 2.0,
        "color": [
          1.0,
          1.0,
          1.0,
          0.75
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0333,
      "life": 0.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "start": 180.0,
            "length": 180.0,
            "colors": [
              [
                0.0478,
                0.2195,
                1.0,
                0.0
              ],
              [
                0.2195,
                0.2195,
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
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n4.effect"
        },
        "faceCamera": true,
        "scale": 2.0,
        "color": [
          1.0,
          1.0,
          1.0,
          0.75
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.05,
      "life": 0.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "ring",
          "ring": {
            "inner": 0.0,
            "band": 0.5,
            "start": 180.0,
            "length": 180.0,
            "colors": [
              [
                0.0478,
                0.2195,
                1.0,
                0.0
              ],
              [
                0.2195,
                0.2195,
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
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n4.effect"
        },
        "faceCamera": true,
        "scale": 2.0,
        "color": [
          1.0,
          1.0,
          1.0,
          0.75
        ],
        "look": {"kind": "emissive"}
      },
      "at": 0.0667,
      "life": 0.1667
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n5.emitter"
        }
      },
      "at": 0.0833
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n6.emitter"
        }
      },
      "at": 0.0333
    },
    {
      "node": {
        "kind": "emitter",
        "asset": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Water_Impact/n7-0-0.emitter"
        }
      },
      "at": 0.0,
      "velocity": [
        0.0,
        6.0,
        0.0
      ],
      "acceleration": [
        0.0,
        -36.0,
        0.0
      ]
    },
    {
      "node": {
        "kind": "light",
        "color": [
          0.168,
          0.5362,
          1.0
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
      "at": 0.0833,
      "life": 0.3
    },
    {
      "node": {
        "kind": "shake",
        "trauma": 0.4
      },
      "at": 0.0833
    }
  ],
  "duration": 0.65,
  "events": [
    {
      "name": "impact",
      "time": 0.0833
    }
  ]
});
