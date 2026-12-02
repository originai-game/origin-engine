import { file } from '@origingame/engine/author';
// Converted from Effekseer by og vfx import.
export default file.vfx({
  "elements": [
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": {
            "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/model-icicle3"
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/n0-0-0.effect"
        },
        "scale": 0.3333,
        "color": [
          1.0,
          1.0,
          1.0,
          0.7529
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.0,
      "offset": [
        0.7,
        0.0,
        0.5
      ],
      "rotate": [
        0.0,
        30.0,
        0.0
      ],
      "life": 0.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": {
            "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/model-icicle3"
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/n1-0-0.effect"
        },
        "scale": 0.35,
        "color": [
          1.0,
          1.0,
          1.0,
          0.7529
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.0,
      "offset": [
        0.35,
        -0.125,
        -0.5
      ],
      "life": 0.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": {
            "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/model-icicle1"
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/n2-0-0.effect"
        },
        "scale": 0.2917,
        "color": [
          1.0,
          1.0,
          1.0,
          0.7529
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.0,
      "offset": [
        -0.35,
        0.25,
        0.5
      ],
      "rotate": [
        0.0,
        30.0,
        0.0
      ],
      "life": 0.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": {
            "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/model-icicle3"
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/n3-0-0.effect"
        },
        "scale": 0.35,
        "color": [
          1.0,
          1.0,
          1.0,
          0.7529
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.0,
      "offset": [
        -0.75,
        -0.125,
        0.0
      ],
      "life": 0.1667
    },
    {
      "node": {
        "kind": "mesh",
        "shape": {
          "kind": "model",
          "asset": {
            "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/model-icicle3"
          }
        },
        "effect": {
          "$ogRef": "base/vfx/effekseer-magicalxspiral/Icicle2/n4-0-0.effect"
        },
        "scale": 0.3333,
        "color": [
          1.0,
          1.0,
          1.0,
          0.7529
        ],
        "look": {"kind": "emissive", "opacity": 1}
      },
      "at": 0.0,
      "rotate": [
        0.0,
        30.0,
        0.0
      ],
      "life": 0.1667
    }
  ],
  "duration": 0.1667,
  "events": [
    {
      "name": "impact",
      "time": 0.0
    }
  ]
});
