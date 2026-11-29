<!-- Generated from crates/og-api/api/ and checked input/component declarations by og api gen. -->

<a id="file-grammar"></a>
### `file:grammar`

A `grammar` content declaration, checked against the input below.

Also known as: shape grammar, procedural building, facade, CGA, split grammar, house generator, roof, windows

#### Example: `content/grammars/house.ts`

A worked example `og api gen` cooks: `base/grammars/house` (grammar, read by the cook of `base/districts/village`).

```ts
import { file } from "@origingame/engine/author";

// A shape grammar for a house on a lot: extrude to `height`, split the
// front into floors and window bays, and put a hipped roof on top.
export default file.grammar({
  params: { height: 7, floor: 3 },
  start: "Lot",
  rules: {
    Lot: [{ op: "extrude", depth: "height", faces: { front: "Facade", sides: "Wall", top: "Roof" } }],
    Facade: [{ op: "split", axis: "y", parts: [{ size: "repeat", length: "floor", rule: "Floor" }] }],
    Floor: [{ op: "split", axis: "x", parts: [{ size: "repeat", length: 2.5, rule: "Bay" }] }],
    Bay: [{ op: "split", axis: "x", parts: [
      { size: "fill", length: 1, rule: "Wall" },
      { size: "abs", length: 1.1, rule: "Window" },
      { size: "fill", length: 1, rule: "Wall" },
    ] }],
    Window: [{ op: "recess", depth: 0.1 }, { op: "label", label: "glass" }],
    Wall: [{ op: "label", label: "wall" }],
    Roof: [{ op: "roof", roof: { kind: "hip", angle: 30 }, overhang: 0.3, slope: "Tiles" }],
    Tiles: [{ op: "label", label: "roof" }],
  },
});
```

Checked `file["grammar"](input)` declaration from `@origingame/engine/author`.

```ts
export type Input = ({
readonly "params"?: (Readonly<Record<string, (number)>>);
readonly "rules": (Readonly<Record<string, (ReadonlyArray<(InputDefinitions["Operation"])> | (number extends ((InputDefinitions["Operation"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never))>>);
readonly "start": (string);
});
export interface InputDefinitions {
readonly "Axis": ("x" | "y") & (string);
readonly "CaseArm": ({
readonly "condition": (InputDefinitions["Condition"]);
readonly "rule": (string);
});
readonly "Condition": (((({
readonly "kind": ("wider") & (string);
readonly "value": (InputDefinitions["Number"]);
})) & { readonly "at"?: never; readonly "axis"?: never; readonly "name"?: never; }) | ((({
readonly "kind": ("taller") & (string);
readonly "value": (InputDefinitions["Number"]);
})) & { readonly "at"?: never; readonly "axis"?: never; readonly "name"?: never; }) | ((({
readonly "kind": ("param") & (string);
readonly "name": (string);
readonly "value": (InputDefinitions["Number"]);
})) & { readonly "at"?: never; readonly "axis"?: never; }) | ((({
readonly "at": (number);
readonly "axis": (InputDefinitions["Axis"]);
readonly "kind": ("index") & (string);
})) & { readonly "name"?: never; readonly "value"?: never; }));
/** A content identity, never a runtime handle or an instruction to evaluate
another entry. The project graph validates names, existence, subresources,
module access and target kinds. A field declares its allowed kinds with
`x-og-ref-kinds` schema metadata, not a second kind inside this token.
`x-og-ref-factories` instead requires an original declaration (no suffix),
for source consumers such as parameterized model programs or theme recipes. */
readonly "ContentRef": ({
readonly "$ogRef": (string);
});
readonly "Faces": ({
readonly "back"?: ((string) | (null));
readonly "bottom"?: ((string) | (null));
readonly "front"?: ((string) | (null));
readonly "side"?: ((string) | (null));
readonly "sides"?: ((string) | (null));
readonly "top"?: ((string) | (null));
});
/** A literal or a named grammar parameter. This is not an expression evaluator. */
readonly "Number": (((number)) | ((string)));
readonly "Operation": (((({
readonly "depth": (InputDefinitions["Number"]);
readonly "jamb"?: ((string) | (null));
readonly "op": ("recess") & (string);
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "level": (number);
readonly "op": ("detail") & (string);
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "label": (string);
readonly "op": ("label") & (string);
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "depth": (InputDefinitions["Number"]);
readonly "faces": (InputDefinitions["Faces"]);
readonly "op": ("extrude") & (string);
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "eave"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "axis": (InputDefinitions["Axis"]);
readonly "op": ("split") & (string);
readonly "parts": (ReadonlyArray<(InputDefinitions["SplitPart"])> | (number extends ((InputDefinitions["SplitPart"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "arms"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "border": (string);
readonly "inner": (string);
readonly "op": ("inset") & (string);
readonly "width": (InputDefinitions["Number"]);
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; }) | ((({
readonly "eave"?: ((string) | (null));
/** The fascia and barge boards' rule (default: `eave`, else `slope`). */
readonly "fascia"?: ((string) | (null));
readonly "gable"?: ((string) | (null));
readonly "op": ("roof") & (string);
readonly "overhang"?: (((InputDefinitions["Number"])) | ((null)));
readonly "roof": (InputDefinitions["Roof"]);
readonly "slope": (string);
/** The roof's build-up: soffits this far under the slopes, fascia and
barge boards this deep. Omitted: 0, none. */
readonly "thickness"?: (((InputDefinitions["Number"])) | ((null)));
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "faces"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "parts"?: never; readonly "width"?: never; }) | ((({
readonly "model": (InputDefinitions["ContentRef"]);
readonly "op": ("insert") & (string);
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "op": ("pick") & (string);
readonly "options": (ReadonlyArray<(InputDefinitions["WeightedRule"])> | (number extends ((InputDefinitions["WeightedRule"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "arms": (ReadonlyArray<(InputDefinitions["CaseArm"])> | (number extends ((InputDefinitions["CaseArm"])) ? Readonly<Int8Array | Uint8Array | Uint8ClampedArray | Int16Array | Uint16Array | Int32Array | Uint32Array | Float32Array | Float64Array> : never));
readonly "op": ("case") & (string);
readonly "otherwise"?: ((string) | (null));
})) & { readonly "axis"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }) | ((({
readonly "op": ("drop") & (string);
})) & { readonly "arms"?: never; readonly "axis"?: never; readonly "border"?: never; readonly "depth"?: never; readonly "eave"?: never; readonly "faces"?: never; readonly "fascia"?: never; readonly "gable"?: never; readonly "inner"?: never; readonly "jamb"?: never; readonly "label"?: never; readonly "level"?: never; readonly "model"?: never; readonly "options"?: never; readonly "otherwise"?: never; readonly "overhang"?: never; readonly "parts"?: never; readonly "roof"?: never; readonly "slope"?: never; readonly "thickness"?: never; readonly "width"?: never; }));
/** A roof over the face's straight skeleton, so any simple footprint takes
one. A gable end is an edge whose two corners turn convex and that is
shorter than both neighbours; a gambrel or mansard breaks `rise` metres
above the eaves to its `upper` pitch. */
readonly "Roof": (((({
readonly "kind": ("flat") & (string);
})) & { readonly "angle"?: never; readonly "rise"?: never; readonly "upper"?: never; }) | ((({
readonly "angle": (InputDefinitions["Number"]);
readonly "kind": ("gable") & (string);
})) & { readonly "rise"?: never; readonly "upper"?: never; }) | ((({
readonly "angle": (InputDefinitions["Number"]);
readonly "kind": ("hip") & (string);
})) & { readonly "rise"?: never; readonly "upper"?: never; }) | (({
readonly "angle": (InputDefinitions["Number"]);
readonly "kind": ("gambrel") & (string);
readonly "rise": (InputDefinitions["Number"]);
readonly "upper": (InputDefinitions["Number"]);
})) | (({
readonly "angle": (InputDefinitions["Number"]);
readonly "kind": ("mansard") & (string);
readonly "rise": (InputDefinitions["Number"]);
/** 0: a flat top. */
readonly "upper": (InputDefinitions["Number"]);
})) | ((({
readonly "angle": (InputDefinitions["Number"]);
readonly "kind": ("shed") & (string);
})) & { readonly "rise"?: never; readonly "upper"?: never; }));
readonly "Size": ("abs" | "fill" | "repeat") & (string);
readonly "SplitPart": ({
readonly "length": (InputDefinitions["Number"]);
readonly "rule": (string);
readonly "size": (InputDefinitions["Size"]);
});
readonly "WeightedRule": ({
readonly "rule": (string);
readonly "weight": (number);
});
}
```
