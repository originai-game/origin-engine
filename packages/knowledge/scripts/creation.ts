// Single source of truth for game creation choices, bilingual labels,
// compatibility rules, inference, and JSON Schema.
//
// `@origingame/create-game` re-exports everything from here
// (`packages/create/bin/knowledge.ts`) without copying it.

import { MUSIC_STYLES } from "./brief.ts";
import { sceneThings, type SceneName } from "./scene.ts";

/** Creation vocabulary, defaults and inference rules. */
export const CREATION_CHOICES = {
  form: ["2d", "2.5d", "3d"],
  genre: ["interactive-film", "action-platformer", "shooter", "rpg", "puzzle-match", "strategy-tower-defense", "racing", "runner", "roguelike-card", "idle", "rhythm", "arena", "open-world"],
  view: ["side-2d", "top-down-2d", "isometric-2.5d", "third-person-3d", "first-person-3d"],
  platform: ["phone-portrait", "phone-landscape", "desktop", "multi"],
  input: ["touch", "keyboard-mouse", "gamepad"],
  players: ["single", "local-multiplayer", "online-lockstep"],
  music: MUSIC_STYLES,
} as const;

type ChoiceKey = keyof typeof CREATION_CHOICES;
type Choice<K extends ChoiceKey> = (typeof CREATION_CHOICES)[K][number];
export type Form = Choice<"form">;
export type View = Choice<"view">;
export type Genre = Choice<"genre">;

type Copy = readonly [enLabel: string, zhLabel: string, enDescription: string, zhDescription: string];

/** Form copy keyed by stable IDs; adding a choice requires both translations. */
export const CHOICE_LABELS = {
  form: {
    "2d": ["2D", "2D", "Flat sprites and tiles, seen from the side or from above.", "平面的精灵与瓦片，从侧面或上方观察。"],
    "2.5d": ["2.5D", "2.5D", "A 3D world seen through a fixed angled camera.", "通过固定斜角镜头观察的三维世界。"],
    "3d": ["3D", "3D", "A 3D world the camera moves through.", "镜头可在其中自由移动的三维世界。"],
  },
  genre: {
    "interactive-film": ["Interactive film", "互动影游", "A story told in segments that branch on the player's choices: footage, live scenes and playable levels.", "随玩家选择分支的影像剧情（形式为互动影游）。"],
    "action-platformer": ["Action platformer", "动作平台", "Run, jump and fight through obstacles.", "奔跑、跳跃并战胜沿途的障碍。"],
    shooter: ["Shooter", "射击", "Aim and shoot while managing movement and cover.", "瞄准射击，配合移动与掩护。"],
    rpg: ["Role-playing", "角色扮演", "Develop characters through quests and combat.", "通过任务与战斗培养角色。"],
    "puzzle-match": ["Puzzle and matching", "解谜消除", "Solve spatial puzzles or match pieces.", "解决空间谜题或匹配消除方块。"],
    "strategy-tower-defense": ["Strategy and tower defense", "策略塔防", "Plan defenses and manage units or resources.", "布置防线，管理单位或资源。"],
    racing: ["Racing", "竞速", "Steer through courses and compete for time.", "驾驭赛道，争取更快的成绩。"],
    runner: ["Runner", "跑酷", "Keep moving while dodging hazards and collecting rewards.", "持续前进，躲避危险并收集奖励。"],
    "roguelike-card": ["Roguelike cards", "肉鸽卡牌", "Build a deck across runs with changing encounters.", "在变化的冒险中构筑牌组。"],
    idle: ["Idle", "放置", "Accumulate progress and upgrades, including offline gains.", "积累进度与升级，支持离线收益。"],
    rhythm: ["Rhythm", "节奏", "Time actions to musical beats.", "跟随音乐节拍完成操作。"],
    arena: ["Arena", "竞技场", "Compete in short encounters inside a bounded arena.", "在限定场地中进行短局对战。"],
    "open-world": ["Open world", "开放世界", "Explore a connected world at your own pace.", "按自己的节奏探索连贯的世界。"],
  },
  view: {
    "side-2d": ["2D side view", "2D 横版", "See movement and jumps from the side.", "从侧面观察移动与跳跃。"],
    "top-down-2d": ["2D top-down", "2D 俯视", "See a flat playfield from above.", "从上方观察平面的游戏场地。"],
    "isometric-2.5d": ["Isometric", "等距 2.5D", "View a 3D world from a fixed angled camera.", "通过固定斜角镜头观察三维世界。"],
    "third-person-3d": ["3D third person", "3D 第三人称", "Follow the character from an outside camera.", "通过角色外部的镜头跟随角色。"],
    "first-person-3d": ["3D first person", "3D 第一人称", "Look through the controlled character's eyes.", "通过受控角色的双眼观察世界。"],
  },
  platform: {
    "phone-portrait": ["Phone portrait", "手机竖屏", "A tall mobile screen with touch by default.", "纵向手机画面，默认触控。"],
    "phone-landscape": ["Phone landscape", "手机横屏", "A wide mobile screen with touch by default.", "横向手机画面，默认触控。"],
    desktop: ["Desktop", "桌面", "A desktop screen with keyboard and mouse by default.", "桌面画面，默认键盘鼠标。"],
    multi: ["Multiple platforms", "多平台", "Adapt to different screens; default to keyboard and mouse.", "适应不同屏幕，默认键盘鼠标。"],
  },
  input: {
    touch: ["Touch", "触控", "Use on-screen movement and action controls.", "使用屏幕上的移动与动作控件。"],
    "keyboard-mouse": ["Keyboard and mouse", "键盘鼠标", "Use keyboard movement and mouse controls.", "使用键盘移动与鼠标操作。"],
    gamepad: ["Gamepad", "手柄", "Use controller sticks and buttons.", "使用手柄摇杆与按键。"],
  },
  players: {
    single: ["Single player", "单人", "One locally controlled player.", "一名本地控制的玩家。"],
    "local-multiplayer": ["Local multiplayer", "本地多人", "Two players share one device.", "两名玩家共用一台设备。"],
    "online-lockstep": ["Online multiplayer", "联网多人", "Players join a deterministic lockstep room.", "玩家加入确定性锁步同步房间。"],
  },
  music: {
    chiptune: ["Chiptune", "芯片音乐", "Retro synthesized tones and short melodic loops.", "复古合成音色与短旋律循环。"],
    orchestral: ["Orchestral", "管弦乐", "Strings, brass and orchestral percussion.", "弦乐、铜管与管弦打击乐。"],
    electronic: ["Electronic", "电子乐", "Synthesizers and electronic rhythms.", "合成器音色与电子节奏。"],
    ambient: ["Ambient", "氛围音乐", "Slow textures that support the scene.", "以缓慢的音色层次烘托场景。"],
    folk: ["Folk", "民谣", "Acoustic instruments and traditional melodies.", "原声乐器与传统旋律。"],
    rock: ["Rock", "摇滚", "Guitars, bass and driving drums.", "吉他、贝斯与有力的鼓点。"],
  },
} satisfies { [K in ChoiceKey]: Record<(typeof CREATION_CHOICES)[K][number], Copy> };

export function localized([en, zh, enDescription, zhDescription]: Copy) {
  return { label: { en, "zh-CN": zh }, description: { en: enDescription, "zh-CN": zhDescription } };
}

/** Chinese catalogue copy; English names and descriptions remain catalogue-owned. */
export const LOOK_ZH: Readonly<Record<string, readonly [string, string]>> = {
  "realistic-outdoor": ["写实户外", "基于物理的户外日光与黄金时段 PBR，物理大气天空、柔和接触阴影与 AgX 电影级色调映射。"],
  "realistic-indoor": ["写实室内", "均衡的室内曝光窗口、暖色间接弹射光、清晰镜面反射与柔和辉光。"],
  cinematic: ["电影感", "变形宽银幕电影质感，ACES 宽容度对比、冷暗暖亮分离、浅景深与细腻胶片颗粒。"],
};

/** Chinese copy of the catalogue's variants, keyed `<look>.<variant>`; English titles and descriptors remain catalogue-owned. */
export const VARIANT_ZH: Readonly<Record<string, readonly [string, string]>> = {};

/** The genre told in segments (og.flow, project.ts's `flow`): its form is the world its live scenes draw in (3d unless named), and it may leave its view out. */
export const FILM_GENRE = "interactive-film";

/** Each form's views; a game's view is one of its form's. */
export const FORM_VIEWS: { readonly [F in Form]: readonly View[] } = {
  "2d": ["side-2d", "top-down-2d"],
  "2.5d": ["isometric-2.5d"],
  "3d": ["third-person-3d", "first-person-3d"],
};

/** Each genre's views, preferred first: a game's default view is the first of its form's (none: the view is left out unless named). */
export const GENRE_VIEWS: { readonly [G in Genre]: readonly View[] } = {
  "interactive-film": [],
  "action-platformer": ["side-2d", "third-person-3d", "isometric-2.5d", "top-down-2d", "first-person-3d"],
  shooter: ["third-person-3d", "first-person-3d", "top-down-2d", "side-2d", "isometric-2.5d"],
  rpg: ["isometric-2.5d", "top-down-2d", "third-person-3d", "side-2d", "first-person-3d"],
  "puzzle-match": ["top-down-2d", "isometric-2.5d", "side-2d", "third-person-3d", "first-person-3d"],
  "strategy-tower-defense": ["isometric-2.5d", "top-down-2d", "third-person-3d", "side-2d", "first-person-3d"],
  racing: ["third-person-3d", "top-down-2d", "isometric-2.5d", "first-person-3d", "side-2d"],
  runner: ["side-2d", "third-person-3d", "top-down-2d", "isometric-2.5d", "first-person-3d"],
  "roguelike-card": ["top-down-2d", "side-2d", "isometric-2.5d", "third-person-3d", "first-person-3d"],
  idle: ["top-down-2d", "side-2d", "isometric-2.5d", "third-person-3d", "first-person-3d"],
  rhythm: ["side-2d", "top-down-2d", "third-person-3d", "isometric-2.5d", "first-person-3d"],
  arena: ["top-down-2d", "isometric-2.5d", "third-person-3d", "side-2d", "first-person-3d"],
  "open-world": ["third-person-3d", "isometric-2.5d", "top-down-2d", "first-person-3d", "side-2d"],
};

/** Something a genre's games usually need, and the entries that answer it. */
export interface GenreNeed {
  readonly need: string;
  /** Names as `og api show` takes them: a module (`physics`), an `og.` name, a file kind (`file:tilemap`), a behavior or a screen. */
  readonly use: readonly string[];
}

/** What a genre's games usually reach for. It installs nothing and requires nothing: the game decides its rules. */
export interface GenreGuide {
  /** What a picture of a realistic 3D one may hold, of `SCENE_3D`'s things. */
  readonly scene: readonly SceneName[];
  /** In the order a game usually stands them up. */
  readonly needs: readonly GenreNeed[];
  /** The built-in UI components its screens usually show, by name; every other one is as free to use. */
  readonly ui: readonly string[];
}

const HERO: GenreNeed = { need: "A hero played from the game's view: its camera, movement and aim input", use: ["rig", "og.systems.rig", "og.rig.attach", "og.rig.move"] };
const BODIES: GenreNeed = { need: "Bodies, ground and walls", use: ["physics", "og.CharacterController", "og.Collider"] };
const CLIMBS: GenreNeed = { need: "People, players or enemies, who vault walls, climb ledges and use ladders", use: ["og.systems.climb", "og.Climber", "og.Ladder"] };
const REACTS: GenreNeed = { need: "People, players or enemies, who flinch at blows, are knocked down and get up again", use: ["og.systems.reaction", "og.Reaction"] };
const SWIMS: GenreNeed = { need: "People, players or enemies, who swim, tread water and dive", use: ["og.systems.swim", "og.Swimmer", "og.Water"] };
const FIGHT: GenreNeed = { need: "Attacks, hits, health and death", use: ["combat", "og.systems.combat", "og.Health", "og.Projectile"] };
const POWERS: GenreNeed = { need: "Abilities with charges and cooldowns, stats, modifiers and status effects", use: ["abilities", "og.systems.abilities", "og.abilities.statValue"] };
const MINDS: GenreNeed = { need: "Enemies and other characters that think and find their way", use: ["ai", "file:behaviour", "nav", "og.NavAgent"] };
const WAVES: GenreNeed = { need: "Enemies who come in waves, from where nobody looks, at a pace that follows the player; what is to be done, won or lost; and the way back after a death", use: ["encounter", "og.systems.encounter", "og.Goal", "og.Respawn"] };
const ITEMS: GenreNeed = { need: "Items held, picked up and dropped", use: ["inventory", "og.systems.inventory", "og.Pickup"] };
const DATA: GenreNeed = { need: "The game's rows as data: items, levels, waves, cards", use: ["table", "file:table"] };
const FEEL: GenreNeed = { need: "Feedback: sound cues and motion", use: ["og.audio.defineCues", "og.audio.cue", "tween"] };
const EFFECTS: GenreNeed = { need: "Effects of the game's own for its hits and abilities, each drawn before it is built (the steps are in file:vfx)", use: ["file:vfx", "og.vfx.spawn"] };
const BEST: GenreNeed = { need: "A best score or time kept between runs", use: ["og.platform.best", "og.platform.submitBest"] };
const SAVES: GenreNeed = { need: "Saves and progress kept by the platform", use: ["platform"] };
const TALK: GenreNeed = { need: "Dialogue and quests", use: ["story", "file:dialogue", "file:quest"] };
const USE: GenreNeed = { need: "Things in the world to use: doors, switches, things to carry", use: ["interact", "og.systems.interact"] };

/** Every genre's first need of its interface: a game that starts from controls ends in the engine's plain look. */
const LOOK: GenreNeed = { need: "An interface designed for this game before its first HUD or menu is written: the whole screen drawn over a frame of play, then its pieces", use: ["Skin", "file:ui-part", "Plate"] };

/** Every genre's first need of its world: what is not in the picture is not built. */
const SCENE: GenreNeed = { need: "A picture of the scene drawn before its first model: `og brief scene` writes the request and lists what a picture in this game's look may hold with the entries that draw it, and `og inspect scene` sets the game's frame beside it", use: ["file:look", "file:scene"] };

/** Every genre's way to be tried: `og play` then says where to go, not which keys to hold for how long. */
const PLAYED: GenreNeed = { need: "A way for `og play` and the tests to play it, written with its controls: who `go:<where>` moves (GameDesc.go), and its own moves as `play:<name>` (GameDesc.play)", use: ["GoDesc", "PlayFn", "commands"] };

/** Each genre's guide: `og api show <genre> --kind genre` lists it with every entry's summary. */
export const GENRE_GUIDES: { readonly [G in Genre]: GenreGuide } = {
  "interactive-film": {
    scene: ["street", "building", "rooms", "age", "hung", "person", "acts", "many", "soaked", "hour", "falls", "lies", "drops", "wind", "lamps", "beams", "mirrors", "bounce", "smoke", "lens"],
    needs: [
      { need: "The story as a flow of segments: footage, cutscenes, levels and minigames", use: ["flow", "file:dialogue"] },
      { need: "Footage and cutscenes", use: ["video", "file:video", "timeline", "file:timeline"] },
      { need: "Choices, hotspots and quick-time events", use: ["og.FlowChoice", "og.FlowInspected", "og.FlowQteResult"] },
      { need: "Chapters, the story so far and endings", use: ["og.FlowChapter", "og.FlowEnded"] },
      SAVES,
    ],
    ui: ["SafeFrame", "DialogueBox", "ChoiceList", "Subtitles", "Backlog", "RichText", "InputGlyph", "MenuPage", "Confirm"],
  },
  "action-platformer": {
    scene: ["land", "far", "soils", "loose", "river", "trees", "under", "climbing", "building", "age", "hung", "acts", "foes", "animals", "clouds", "falls", "lies", "wind", "lamps", "beams", "smoke"],
    needs: [
      HERO,
      { need: "Running, jumping and ground", use: ["physics", "og.PlatformerController", "og.CharacterController", "og.CharacterEvent"] },
      { need: "Levels", use: ["tilemap", "file:tilemap", "file:tileset", "file:scene", "file:prefab"] },
      FIGHT, MINDS, WAVES, ITEMS,
      { need: "Animated characters", use: ["anim", "og.Flipbook", "og.Skeleton2D", "og.AnimationGraph"] },
      EFFECTS, FEEL, BEST,
    ],
    ui: ["Hud", "IconMeter", "BossBar", "DamageNumbers", "AbilitySlot", "Progress", "WorldAnchor", "KeyHints", "MenuList"],
  },
  shooter: {
    scene: ["land", "far", "soils", "paving", "loose", "tracks", "trees", "under", "street", "building", "rooms", "age", "hung", "machines", "person", "acts", "foes", "soaked", "hour", "clouds", "falls", "lies", "drops", "wind", "lamps", "beams", "mirrors", "bounce", "smoke", "lens"],
    needs: [
      HERO,
      { need: "Aiming and mouse look", use: ["og.rig.aim", "og.rig.pointerLock", "og.PointerLock"] },
      { need: "Shots, hits and health", use: ["combat", "og.systems.combat", "og.Projectile", "og.HitVolume", "og.Health"] },
      { need: "Weapons, ammunition and cooldowns", use: ["abilities", "og.systems.abilities", "table"] },
      MINDS, WAVES, BODIES, CLIMBS, REACTS, SWIMS, ITEMS, EFFECTS, FEEL, BEST,
    ],
    ui: ["Hud", "Readout", "Compass", "Minimap", "Progress", "WorldAnchor", "Prompt", "MenuPage", "Confirm"],
  },
  rpg: {
    scene: ["land", "far", "soils", "paving", "loose", "tracks", "river", "bank", "trees", "under", "climbing", "street", "building", "rooms", "age", "hung", "person", "acts", "foes", "many", "animals", "soaked", "hour", "clouds", "falls", "lies", "wind", "lamps", "beams", "mirrors", "smoke", "lens"],
    needs: [HERO, POWERS, FIGHT, { need: "Items, loot and equipment", use: ["inventory", "og.systems.inventory", "table", "file:table"] }, TALK, USE, CLIMBS, REACTS, SWIMS, MINDS, WAVES,
      { need: "Places", use: ["file:scene", "tilemap", "procgen"] }, SAVES, EFFECTS, FEEL],
    ui: ["Hud", "InventoryGrid", "ItemDetail", "Currency", "QuestTracker", "StatusGrid", "DialogueBox", "ChoiceList", "WorldAnchor", "MenuPage", "Confirm", "Viewport3D"],
  },
  "puzzle-match": {
    scene: ["far", "clouds", "wind", "lamps", "beams", "mirrors", "smoke", "lens"],
    needs: [
      { need: "A board that stays in view on any screen", use: ["camera", "og.Camera"] },
      { need: "Picking and dragging cells", use: ["input", "og.Pointers"] },
      { need: "Refills that replay the same from a seed", use: ["rng"] },
      { need: "Levels and goals as data", use: ["table", "file:table"] },
      { need: "Swaps, falls and clears in motion", use: ["tween", "og.audio.defineCues", "og.audio.cue"] },
      EFFECTS, BEST, SAVES,
    ],
    ui: ["SafeFrame", "Button", "Progress", "MenuPage", "Confirm", "Tooltip"],
  },
  "strategy-tower-defense": {
    scene: ["land", "far", "soils", "paving", "loose", "tracks", "river", "bank", "trees", "under", "street", "building", "age", "hung", "machines", "acts", "foes", "many", "animals", "soaked", "hour", "clouds", "falls", "lies", "wind", "lamps", "beams", "smoke"],
    needs: [
      { need: "A camera that pans and zooms over the field", use: ["og.PanCamera", "og.systems.cameras"] },
      { need: "Routes over the field", use: ["nav", "og.nav.gridFromBoxes", "og.NavAgent", "path"] },
      { need: "Towers, units and waves as data", use: ["table", "file:table"] },
      { need: "Shots, hits and health", use: ["combat", "og.systems.combat", "og.Projectile", "og.Health"] },
      POWERS,
      { need: "Placing and selecting with a pointer", use: ["input", "og.Pointers", "createDragDrop", "WorldAnchor", "Pressable"] },
      WAVES,
      { need: "Many units at once", use: ["og.Crowd", "og.CrowdAnimation", "og.anim.crowdMakeup"] },
      { need: "What each side sees", use: ["sight"] },
      EFFECTS, FEEL, BEST,
    ],
    ui: ["SafeFrame", "Button", "Progress", "Tabs", "Tooltip", "WorldAnchor", "Pressable", "AbilitySlot", "InputGlyph"],
  },
  racing: {
    scene: ["land", "far", "soils", "paving", "loose", "tracks", "river", "sea", "bank", "trees", "under", "street", "age", "hung", "many", "soaked", "hour", "clouds", "falls", "lies", "drops", "wind", "lamps", "beams", "mirrors", "smoke", "lens"],
    needs: [
      { need: "A car and what it hits", use: ["physics", "og.Vehicle", "og.Collider"] },
      { need: "Its paint: `carPaint: 1` on the body, or it looks like plastic", use: ["StandardMaterialDesc", "file:materials"] },
      { need: "A camera that chases it", use: ["rig", "og.systems.rig", "og.FollowCamera"] },
      { need: "The track and its line", use: ["path", "terrain", "file:terrain", "file:scene"] },
      { need: "Other drivers", use: ["ai", "file:behaviour"] },
      { need: "Lap times and the best one kept", use: ["time", "og.platform.best", "og.platform.submitBest"] },
      EFFECTS, FEEL,
    ],
    ui: ["Hud", "Gauge", "Readout", "Standings", "KeyHints", "MenuList"],
  },
  runner: {
    scene: ["land", "far", "soils", "paving", "loose", "river", "trees", "under", "climbing", "street", "age", "hung", "many", "animals", "soaked", "hour", "clouds", "falls", "lies", "wind", "lamps", "beams", "smoke"],
    needs: [
      HERO,
      { need: "Running, jumping and ground", use: ["physics", "og.PlatformerController", "og.CharacterController"] },
      { need: "A course made ahead of the runner, the same from a seed", use: ["procgen", "rng"] },
      ITEMS, EFFECTS, FEEL, BEST,
    ],
    ui: ["SafeFrame", "Progress", "InputGlyph", "MenuList"],
  },
  "roguelike-card": {
    scene: ["far", "paving", "rooms", "age", "hung", "person", "acts", "falls", "lamps", "beams", "mirrors", "smoke", "lens"],
    needs: [
      { need: "Cards, relics and encounters as data", use: ["table", "file:table"] },
      { need: "Shuffles and a run's map, the same from a seed", use: ["rng", "procgen"] },
      { need: "Card effects, energy and status effects", use: ["abilities", "og.systems.abilities", "og.Status", "og.Modifier"] },
      { need: "Damage and health", use: ["og.combat.damage", "og.Health"] },
      { need: "Cards dragged from a hand", use: ["createDragDrop", "input"] },
      { need: "Plays in motion", use: ["tween", "og.audio.defineCues", "og.audio.cue"] },
      EFFECTS, SAVES,
    ],
    ui: ["SafeFrame", "Pressable", "Tooltip", "Progress", "RichText", "MenuPage", "Confirm"],
  },
  idle: {
    scene: ["land", "far", "river", "trees", "under", "street", "machines", "acts", "many", "animals", "hour", "clouds", "falls", "lies", "wind", "lamps", "smoke"],
    needs: [
      { need: "Generators and upgrades as data", use: ["table", "file:table"] },
      { need: "Numbers that grow, and what multiplies them", use: ["og.Stat", "og.Modifier", "og.systems.abilities"] },
      { need: "Time, also while away", use: ["time", "platform"] },
      SAVES,
      { need: "Feedback: sound cues and motion", use: ["og.audio.defineCues", "og.audio.cue", "tween"] },
    ],
    ui: ["SafeFrame", "Button", "Progress", "Tabs", "Tooltip", "MenuPage", "Confirm"],
  },
  rhythm: {
    scene: ["far", "hung", "person", "acts", "many", "lamps", "beams", "mirrors", "smoke", "lens"],
    needs: [
      { need: "The song's clock and its beats", use: ["audio", "og.Music", "og.MusicBeat"] },
      { need: "Charts as data", use: ["table", "file:table"] },
      { need: "Presses timed on the tick", use: ["input", "og.KeyDown", "og.PointerDown"] },
      { need: "The player's audio offset", use: ["Slider", "Switch"] },
      EFFECTS, FEEL, BEST,
    ],
    ui: ["SafeFrame", "Progress", "Slider", "InputGlyph", "MenuList"],
  },
  arena: {
    scene: ["far", "soils", "paving", "loose", "climbing", "building", "age", "hung", "person", "acts", "foes", "many", "soaked", "hour", "clouds", "falls", "lies", "wind", "lamps", "beams", "mirrors", "smoke", "lens"],
    needs: [
      HERO, BODIES, CLIMBS, REACTS, SWIMS, FIGHT, POWERS, MINDS, WAVES,
      { need: "Rounds between players on one room", use: ["net", "og.Lockstep"] },
      { need: "Standings", use: ["platform"] },
      EFFECTS, FEEL,
    ],
    ui: ["Hud", "Progress", "BossBar", "DamageNumbers", "AbilitySlot", "StatusGrid", "WorldAnchor", "InputGlyph", "MenuPage", "Confirm"],
  },
  "open-world": {
    scene: ["land", "far", "soils", "paving", "loose", "tracks", "river", "sea", "bank", "trees", "under", "climbing", "street", "building", "rooms", "age", "hung", "machines", "person", "acts", "foes", "many", "animals", "soaked", "hour", "clouds", "falls", "lies", "drops", "wind", "lamps", "beams", "mirrors", "bounce", "smoke", "lens"],
    needs: [
      HERO,
      { need: "A large world loaded in pieces", use: ["stream", "scene"] },
      BODIES, CLIMBS, REACTS, SWIMS, USE, ITEMS, TALK, MINDS, WAVES, SAVES, EFFECTS, FEEL,
    ],
    ui: ["Hud", "QuestTracker", "Compass", "Minimap", "Prompt", "Progress", "WorldAnchor", "Toaster", "KeyHints", "MenuPage", "Confirm"],
  },
};

/** Compact pointer returned by `og create --json` so an agent knows which `og api show` entries to inspect first. */
export interface GenrePointerNeed {
  readonly need: string;
  readonly apiEntries: readonly string[];
}

export interface GenrePointers {
  readonly genre: Genre;
  readonly needs: readonly GenrePointerNeed[];
  readonly ui: readonly string[];
}

/** First-turn API and UI pointers for `genre` (derived directly from `GENRE_GUIDES`). */
export function genrePointers(genre: Genre): GenrePointers {
  const guide = GENRE_GUIDES[genre];
  return {
    genre,
    needs: [...guide.needs, SCENE, LOOK, PLAYED].map((n) => ({ need: n.need, apiEntries: n.use })),
    ui: guide.ui,
  };
}

/** Every genre with its label, views and guide, in creation order: the data of `og api`'s genre pages. */
export function genreGuides() {
  return CREATION_CHOICES.genre.map(id => {
    const [label, , description] = CHOICE_LABELS.genre[id];
    return { id, label, description, views: GENRE_VIEWS[id], ui: GENRE_GUIDES[id].ui, scene: sceneThings(GENRE_GUIDES[id].scene), needs: [...GENRE_GUIDES[id].needs, LOOK, PLAYED] };
  });
}

/** The form a view belongs to. */
export function formOf(view: View): Form {
  return view.endsWith("-2d") ? "2d" : view.endsWith("-2.5d") ? "2.5d" : "3d";
}

/** The create block's fields, in its order. */
export const CREATION_FIELDS = ["form", "genre", "view", "look", "variant", "platform", "input", "players", "lang", "music"] as const;

/** A game's default view: its genre's first view of its form. */
export function defaultView(genre: Genre, form: Form, views: readonly string[] = FORM_VIEWS[form]): View | undefined {
  return GENRE_VIEWS[genre].find(v => formOf(v) === form && views.includes(v));
}

export type CreationChoices = { readonly [K in Exclude<ChoiceKey, "view">]: Choice<K> } & {
  /** Left out by an interactive film that names none: its segments frame themselves. */
  readonly view?: View;
  /** Absent: realistic engine rendering, without an art contract. Input `none` clears a selection. */
  readonly look?: string;
  /** One of the look's variants; absent: the look as it is. */
  readonly variant?: string;
  readonly lang: readonly string[];
};
export type CreationInput = { -readonly [K in keyof CreationChoices]?: CreationChoices[K] };

const RULES: Partial<Record<ChoiceKey, readonly (readonly [string, RegExp])[]>> = {
  genre: [["interactive-film", /interactive.(film|movie)|\bfmv\b|互动影游|互动电影|影游/i], ["arena", /arena|竞技|对战/i], ["shooter", /shoot|\bfps\b|射击/i], ["rpg", /\brpg\b|role.play|角色扮演/i], ["puzzle-match", /puzzle|match.?3|解谜|消除/i], ["strategy-tower-defense", /strategy|tower.defen|策略|塔防/i], ["racing", /rac(e|ing)|赛车/i], ["runner", /runner|跑酷/i], ["roguelike-card", /rogue|deck|card|卡牌/i], ["idle", /idle|incremental|放置/i], ["rhythm", /rhythm|节奏/i], ["open-world", /open.world|探索/i], ["action-platformer", /platform|action|动作|跳跃/i]],
  view: [["isometric-2.5d", /isometric|2\.5d|等距/i], ["first-person-3d", /first.person|\bfps\b|第一人称/i], ["third-person-3d", /third.person|\b3d\b|第三人称/i], ["top-down-2d", /top.down|俯视/i], ["side-2d", /side.scroll|platform|\b2d\b|\bpixel\b|\b(?:8|16)[- ]?bit\b|\bgameboy\b|\bhandheld\b|横版|跳跃|像素|掌机/i]],
  platform: [["phone-landscape", /phone.landscape|手机横屏/i], ["phone-portrait", /portrait|mobile|phone|手机|竖屏/i], ["multi", /multi.platform|cross.platform|多端/i]],
  input: [["gamepad", /gamepad|controller|手柄/i], ["touch", /touch|触屏/i]],
  players: [["online-lockstep", /online|lockstep|联网/i], ["local-multiplayer", /local.multiplayer|couch|同屏/i]],
  music: [["chiptune", /chiptune|芯片/i], ["orchestral", /orchestra|管弦/i], ["electronic", /electronic|电子/i], ["folk", /folk|民族/i], ["rock", /\brock\b|摇滚/i]],
};

const SLUG = "^[a-z0-9]+(-[a-z0-9]+)*$";

/** JSON Schema for the platform's creation form. Look slugs come from the existing catalogue. */
export function creationSchema(looks: readonly string[]) {
  return {
    $schema: "https://json-schema.org/draft/2020-12/schema",
    type: "object",
    additionalProperties: false,
    required: CREATION_FIELDS.filter(k => k !== "variant" && k !== "view" && k !== "look"),
    properties: {
      ...Object.fromEntries(Object.entries(CHOICE_LABELS).map(([key, labels]) => [key, {
        type: "string", enum: Object.keys(labels),
        "x-labels": Object.fromEntries(Object.entries(labels).map(([value, copy]) => [value, localized(copy)])),
      }])),
      look: { type: "string", enum: ["none", ...looks], default: "none", "x-labels": Object.fromEntries(looks.map(slug => {
        const copy = LOOK_ZH[slug];
        return [slug, copy ? { label: { "zh-CN": copy[0] }, description: { "zh-CN": copy[1] } } : {}];
      })) },
      variant: { type: "string", pattern: SLUG, description: "One of the look's variants (the document's compat.looks[look].variants)." },
      lang: { type: "array", minItems: 1, uniqueItems: true, items: { type: "string", pattern: "^[A-Za-z]{2,3}(-[A-Za-z0-9]{2,8})*$" } },
    },
    // A game's view is one of its form's; every genre but interactive-film names one.
    allOf: [
      { if: { properties: { genre: { not: { const: FILM_GENRE } } } }, then: { required: ["view"] } },
      { if: { properties: { look: { const: "none" } } }, then: { not: { required: ["variant"] } } },
      ...(["2d", "2.5d", "3d"] as const).map(form => ({ if: { properties: { form: { const: form } } }, then: { properties: { view: { enum: [...FORM_VIEWS[form]] } } } })),
    ],
  };
}

/** Validate a partial selection at the API/CLI boundary; explicit choices always win inference. */
export function parseCreationInput(value: unknown): CreationInput {
  if (!value || typeof value !== "object" || Array.isArray(value)) throw new Error("creation choices must be an object");
  const result: Record<string, unknown> = {};
  for (const [key, item] of Object.entries(value)) {
    if (key === "mood") {
      // Removed from the creation choices (the owner, 2026-11-20): a look draws in its own declared mood.
      throw new Error('mood is no longer a creation choice: a look draws in its own mood (its preset\'s or variant\'s); to change it, write mood "<word>" in the game\'s look file');
    } else if (key === "look" || key === "variant") {
      if (typeof item !== "string" || !/^[a-z0-9]+(?:-[a-z0-9]+)*$/.test(item)) throw new Error(`${key} must be a catalogue slug`);
    } else if (key === "lang") {
      if (!Array.isArray(item) || !item.length || item.some(v => typeof v !== "string" || !/^[A-Za-z]{2,3}(?:-[A-Za-z0-9]{2,8})*$/.test(v)) || new Set(item).size !== item.length) throw new Error("lang must be a nonempty list of distinct language tags");
    } else {
      const entry = Object.entries(CREATION_CHOICES).find(([name]) => name === key);
      if (!entry || typeof item !== "string" || !entry[1].some(v => v === item)) throw new Error(`${key}: choose ${entry?.[1].join(", ") ?? "a known creation field"}`);
    }
    result[key] = item;
  }
  return result as CreationInput;
}

/**
 * Deterministic suggestions, not an LLM: the caller confirms them.
 * The form comes from an explicit form or view, then the premise, then `defaults`; a game's view is
 * one of its form's (its genre's first when nothing names one). An interactive film is form 3d unless named, and has no view unless named.
 */
export function inferCreationChoices(premise: string, input: CreationInput = {}, defaults: CreationInput = {}): CreationChoices {
  const inferred: Record<string, string> = {};
  for (const [key, rules] of Object.entries(RULES)) {
    const match = rules.find(([, pattern]) => pattern.test(premise));
    if (match) inferred[key] = match[0];
  }
  const validated = parseCreationInput(input), fallback = parseCreationInput(defaults), suggestions = parseCreationInput(inferred);
  if (validated.form && validated.view && formOf(validated.view) !== validated.form) throw new Error(`view ${validated.view} is ${formOf(validated.view)}, not form ${validated.form}; a ${validated.form} view is one of ${FORM_VIEWS[validated.form].join(", ")}`);
  const platform = validated.platform ?? suggestions.platform ?? fallback.platform ?? "desktop";
  const players = validated.players ?? suggestions.players ?? fallback.players ?? "single";
  const viewForm = (v?: View) => v && formOf(v);
  const genre = validated.genre ?? suggestions.genre ?? fallback.genre ?? "action-platformer";
  const film = genre === FILM_GENRE;
  const form: Form = validated.form ?? viewForm(validated.view) ?? (film ? "3d" : undefined) ?? suggestions.form ?? viewForm(suggestions.view) ?? fallback.form ?? viewForm(fallback.view) ?? (players === "single" ? "3d" : "2d");
  const lang = validated.lang ?? suggestions.lang ?? fallback.lang ?? (/[\u3040-\u30ff]/u.test(premise) ? ["ja"] : /[\u4e00-\u9fff]/u.test(premise) ? ["zh"] : ["en"]);
  const view = validated.view ?? (film ? undefined : [suggestions.view, fallback.view].find(v => v && formOf(v) === form) ?? defaultView(genre, form)!);
  const pick = <K extends "look" | "music" | "input">(k: K, base: CreationChoices[K]) => validated[k] ?? suggestions[k] ?? fallback[k] ?? base;
  const look = pick("look", undefined);
  const noLook = look === undefined || look === "none";
  const variant = noLook ? validated.variant : (validated.variant ?? fallback.variant);
  return {
    form, genre, ...(view === undefined ? {} : { view }), ...(noLook ? {} : { look }), ...(variant === undefined ? {} : { variant }),
    platform,
    input: pick("input", platform.startsWith("phone-") ? "touch" : "keyboard-mouse"),
    players, lang, music: pick("music", "ambient"),
  };
}
