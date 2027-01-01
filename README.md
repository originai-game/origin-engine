<div align="center">

# Origin Engine

**A game engine made for AI agents to build with.**<br>
Rust underneath, TypeScript on top. Runs on Linux, macOS, Windows and in the browser.

[Website](https://origingame.ai/engine) · [Features](https://origingame.ai/engine/features) · [Documentation](https://origingame.ai/engine/docs) · [Get started](#get-started)

<img src=".github/readme/glider.webp" alt="A hang glider banks over mountain islands at sunset" width="100%">

<sub>A gliding game an agent made with the engine, its interface included.</sub>

</div>

Describe a world in a few lines of TypeScript and the engine builds it: the
land, the water, the weather, houses you can walk into. An agent looks up each
piece from the command line, plays what it made, sees the picture, and goes on
from there.

Every picture on this page was captured from the engine.

## What it can do

<table>
<tr>
<td width="50%" valign="top">
<a href="https://origingame.ai/engine/features/valley"><img src=".github/readme/waterfall.webp" alt="A waterfall drops between layered cliffs into a pool"></a>
<b>Landscapes</b><br>
Terrain, cliffs, rivers, waterfalls and forests, generated from a description.
</td>
<td width="50%" valign="top">
<img src=".github/readme/storybook.webp" alt="The same kind of valley in a painted storybook look">
<b>More than one look</b><br>
The same world, realistic or painted like a storybook.
</td>
</tr>
<tr>
<td valign="top">
<a href="https://origingame.ai/engine/features/sea"><img src=".github/readme/storm.webp" alt="A lifeboat climbs a wave in a storm"></a>
<b>Open sea</b><br>
Waves that carry a boat, with wake, spray and foam.
</td>
<td valign="top">
<a href="https://origingame.ai/engine/features/weather"><img src=".github/readme/snow.webp" alt="A fisherman walks down a street under fresh snow"></a>
<b>Weather</b><br>
Rain wets a street and fills its puddles. Snow settles on roofs, ground and clothes.
</td>
</tr>
<tr>
<td valign="top">
<a href="https://origingame.ai/engine/features/street"><img src=".github/readme/tavern.webp" alt="The inside of a tavern, with set tables and a lit fireplace"></a>
<b>Buildings to walk into</b><br>
A tavern, a shop, a whole village: furnished, lit, and ready for characters to find their way.
</td>
<td valign="top">
<img src=".github/readme/street.webp" alt="A town street with cars and people">
<b>Living streets</b><br>
Residents and traffic that go about their day.
</td>
</tr>
<tr>
<td valign="top">
<a href="https://origingame.ai/engine/features/crowd"><img src=".github/readme/breach.webp" alt="A crowd of soldiers pours through a broken wall at night"></a>
<b>Crowds and destruction</b><br>
Walls break where they are hit, and an army comes through the gap.
</td>
<td valign="top">
<img src=".github/readme/effect.webp" alt="Burning blades of rock burst from the ground around a knight">
<b>Effects</b><br>
Fire, smoke, light and debris, composed in layers for each game.
</td>
</tr>
</table>

There is more on the [features page](https://origingame.ai/engine/features):
cloth, lighting, modelling, character rigs and automated play.

## Games made with it

The engine hands over no ready-made interface, so each game draws its own.

<table>
<tr>
<td width="50%"><img src=".github/readme/dungeon.webp" alt="A knight fights a burning warden in a dungeon"></td>
<td width="50%"><img src=".github/readme/smithy.webp" alt="A hammer strikes a glowing blade on an anvil"></td>
</tr>
<tr>
<td><img src=".github/readme/cargo.webp" alt="The cargo screen of a space salvage game"></td>
<td><img src=".github/readme/rally.webp" alt="A rally car heads for a river crossing"></td>
</tr>
</table>

## Get started

The engine's tool, `og`, runs on [Bun](https://bun.sh). You do not need Rust to
make a game.

Linux and macOS:

```sh
curl -fsSL https://origingame.ai/downloads/engine/install.sh | sh
```

Windows, in PowerShell:

```powershell
irm https://origingame.ai/downloads/engine/install.ps1 | iex
```

Then make a game and open it:

```sh
og create my-game
cd my-game
og dev
```

A new game opens in an empty world. This file, `content/places/tavern.ts`, is a
whole tavern, with its rooms, stairs, furniture and lamps:

```ts
import { file } from "@origingame/engine/author";

export default file.place({ use: "tavern" });
```

`og api show file:place/tavern` prints the game that lets you walk into it.

## Working with an agent

Open the new project in your coding agent and say what you want to play. The
project's own `AGENTS.md` tells it how to work, and these commands do the rest:

| Command | What it does |
| --- | --- |
| `og api find`, `og api show` | Look up any part of the engine, with examples |
| `og brief` | Write the request for a concept picture before building a scene, a screen or an effect |
| `og play` | Play the running game step by step and take screenshots |
| `og check`, `og test` | Check the project and run its tests |
| `og explore` | Search the game for states nobody thought to try |
| `og build` | Export the game for the web |

The simulation is deterministic: the same input gives the same game, so a play
session can be saved as a test or a video.

## Working on the engine

The Rust crates are in `crates/`, the TypeScript packages in `packages/`, and
example games in `showcase/`. Rust's version is pinned in `rust-toolchain.toml`.

```sh
scripts/install-tools.sh   # the tools the checks need
scripts/check.sh           # the checks to run before handing in a change
```

Read [AGENTS.md](AGENTS.md) first: it says who owns what and how changes land.

## License

[MIT](LICENSE). Third-party code in `third_party/` and some media keep their own
terms; see the notices beside them before reusing either.
