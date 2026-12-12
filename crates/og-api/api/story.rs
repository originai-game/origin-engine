//! Dialogue and quests from checked file.dialogue and file.quest TypeScript declarations, cooked as native data. Stable node, line and choice IDs are independent of localization keys. Quests declare stages, objectives and rewards. External Yarn Spinner 3.2.2 uses an explicit input.text import, never automatic scanning.
//! Load in setup, start a conversation, read view, then advance or choose. Lines resolve through og.i18n. Barks declare topics the engine schedules. Saves retain stable continuations; a missing saved continuation is an error.
#![og::module(story, split(story), core(Story, DialogueShown, QuestUpdated, StoryEvent))]

/// How Yarn node and line groups choose eligible content. All random draws use the checkpointed story RNG fork.
pub enum StorySaliency {
    /// First eligible content in source order.
    first,
    /// Most specific eligible condition, with source order breaking ties.
    best,
    /// Least viewed eligible content, then most specific, with source order breaking ties.
    bestLeastRecentlyViewed,
    /// Least viewed, then most specific, with random ties.
    randomBestLeastRecentlyViewed,
    /// Prefer conditional content over fallback content; draw ties by #weight (the engine default).
    conditionalFirstWeighted,
}

/// Select this world's Yarn content strategy after loading its story. The strategy and view counts are saved with the story.
#[og::returns("Refused before a story is loaded or for an unknown strategy.")]
pub fn setSaliency(
    /// The world.
    world: World,
    /// The selection strategy.
    strategy: StorySaliency,
) -> Result<Void> {
}

/// The story's counters (written by og.story; the story itself is a state block). Registered at the first og.story.load.
#[og::resource]
pub struct Story {
    /// Lines shown so far (DialogueView.seq of the latest).
    #[og::readonly]
    pub lines: u32,
    /// Conversations not yet ended.
    #[og::readonly]
    pub conversations: u32,
    /// Quests started and not yet completed or failed.
    #[og::readonly]
    pub activeQuests: u32,
    /// Seconds og.CameraBrain blends to a line's shot (its soloBlend while the story holds the solo); 0 leaves the blend to the shot's own og.VirtualCamera.
    #[og::default(0)]
    #[og::min(0)]
    #[og::max(10)]
    #[og::unit(s)]
    #[og::tunable]
    pub shotBlend: f32,
}

/// A conversation shows a new line (start the voice, reset the reveal). Sent before the game's systems, the tick after the call that moved it.
#[og::event]
pub struct DialogueShown {
    /// The conversation.
    pub conversation: u32,
    /// The line's DialogueView.seq.
    pub seq: u32,
}

/// A conversation ended: its top-level Yarn node returned, reached `<<stop>>`, or og.story.stop stopped it. Sent the tick after.
#[og::event]
pub struct DialogueEnded {
    /// The conversation.
    pub conversation: u32,
}

/// An active check was rolled (d20 plus the stat against the target): reveal the roll. Sent the tick after.
#[og::event]
pub struct DialogueCheck {
    /// The conversation.
    pub conversation: u32,
    /// The variable read as the stat.
    pub stat: String,
    /// What the roll plus the stat had to reach.
    pub target: f32,
    /// The d20, 1 to 20.
    pub roll: u32,
    /// Whether roll + stat reached the target.
    pub passed: bool,
}

/// A quest started, counted, changed stage, completed or failed. Sent the tick after.
#[og::event]
pub struct QuestUpdated {
    /// The quest's id.
    pub quest: String,
    /// active, completed or failed.
    pub status: String,
}

/// An entity barked (og.story.bark or og.story.ambient): show its line over it with og.story.barks. Sent the tick after it was asked for.
#[og::event]
pub struct BarkSaid {
    /// Who barked.
    pub entity: Entity,
    /// The bark's id in its dialogue.
    pub bark: String,
    /// The line's i18n key.
    pub key: String,
    /// The line's number (BarkView.seq).
    pub seq: u32,
}

/// A Yarn command such as `<<give_sword {$amount}>>`: open the shop, give the sword, play the cutscene. Sent the tick after.
#[og::event]
pub struct StoryEvent {
    /// The conversation that emitted it.
    pub conversation: u32,
    /// The command name.
    pub name: String,
    /// Its argument, evaluated and written as text (empty without one).
    pub arg: String,
}

/// A loaded dialogue or quest.
pub struct StoryAsset {
    /// dialogue or quest.
    pub kind: String,
    /// A dialogue's name or a quest's id: what og.story.start and og.story.startQuest take.
    pub name: String,
    /// A dialogue's nodes, in order (a quest: its stages).
    pub nodes: List<String>,
    /// A dialogue's speakers (a quest: none).
    pub speakers: List<String>,
    /// Declared variables: Yarn declarations are global unless listed in a #og-local file tag.
    pub variables: List<String>,
}

/// A conversation to start.
#[og::desc]
pub struct StartDesc {
    /// The dialogue's name (StoryAsset.name).
    pub dialogue: String,
    /// The node to start at (empty: the first non-bark Yarn node).
    pub node: String,
    /// Speaker ids to the entities playing them, `{ smith: entity }`: SpeakerView.entity (for a speech bubble or a camera). While a line shows, og.story stages its speaker's entity: a line's `expression` that names a morph target of its og.Skeleton is held at weight 1 in its og.Blendshapes (and let go when the line moves on), and its og.LookAt.target is the first other cast entity with an og.Transform.
    pub cast: WireValue,
    /// Starting values for #og-local variables, `{ mood: 2 }`.
    pub vars: WireValue,
    /// A node header, such as `og-flow`: entering a node that has it holds the conversation there (DialogueView.held) until og.story.advance runs the node. Empty: never. og.flow starts its conversation with `og-flow`.
    pub hold: String,
}

/// Who speaks a line.
pub struct SpeakerView {
    /// The speaker's id (`narrator` for the narrator).
    pub id: String,
    /// Its name, resolved in the active locale (empty for the narrator); for a line og.story.say said, the speaker's id as given.
    pub name: String,
    /// The entity playing it (StartDesc.cast; 0: none).
    pub entity: Entity,
    /// A portrait image's asset path (empty: none).
    pub portrait: String,
    /// The portrait's variant: the line's `expression`, else the speaker's.
    pub expression: String,
    /// left, right or center (VN staging).
    pub side: String,
}

/// A choice's check.
pub struct CheckView {
    /// The variable read as the stat.
    pub stat: String,
    /// What the stat (passive) or a d20 plus the stat (active) must reach.
    pub target: f32,
    /// The chance it passes, 0 to 1: an active check's share of the d20's faces that pass; a passive one's 1 or 0.
    pub chance: f32,
    /// passive (a threshold that enables the choice) or active (rolled when chosen).
    pub kind: String,
}

/// A choice the node offers (hidden ones are left out).
pub struct ChoiceView {
    /// What og.story.choose takes: its place among the node's choices, hidden ones counted.
    pub index: u32,
    /// Its id within the node.
    pub id: String,
    /// Its text, resolved in the active locale.
    pub text: String,
    /// Yarn attributes on the plain text, in Unicode scalar offsets; unknown attributes are preserved.
    pub spans: List<TextSpan>,
    /// Its i18n key.
    pub key: String,
    /// The arguments its text was resolved with.
    pub args: WireValue,
    /// Whether it can be chosen now (its `if` holds and a passive check passes).
    pub enabled: bool,
    /// Why it is disabled, resolved in the active locale (empty without a `reason`).
    pub reason: String,
    /// The reason's i18n key.
    pub reasonKey: String,
    /// The arguments the reason was resolved with.
    pub reasonArgs: WireValue,
    /// Chosen before in this conversation (drawn muted).
    pub visited: bool,
    /// The game's word for its icon: leave, trade, attack, lie...
    pub kind: String,
    /// Its check, if it has one.
    pub check: Option<CheckView>,
    /// Its hashtags by name: `#hotspot:knife` is `{ hotspot: "knife" }`, `#default` is `{ default: "" }` (the line's own `#line` included).
    pub tags: WireValue,
}

/// A node's choice timer.
pub struct TimerView {
    /// Ticks until it runs out.
    pub ticksLeft: u32,
    /// Its length in ticks.
    pub ticksTotal: u32,
    /// The ChoiceView.index taken when it runs out.
    pub defaultChoice: u32,
}

/// An active check's roll.
pub struct RollView {
    /// The variable read as the stat.
    pub stat: String,
    /// What the roll plus the stat had to reach.
    pub target: f32,
    /// The d20, 1 to 20.
    pub roll: u32,
    /// Whether it passed.
    pub passed: bool,
}

/// What a conversation shows now: the line in full (the `DialogueBox` control draws it and paces its own reveal; `ChoiceList` draws the choices), its speaker and the choices, if it waits on them.
pub struct DialogueView {
    /// The conversation.
    pub conversation: u32,
    /// The node it is in.
    pub node: String,
    /// Counts lines shown across the story: a new number is a new line, even when a node repeats.
    pub seq: u32,
    /// The line had been read before it was shown (skip-read, a dimmed backlog); og.story.reset keeps what was read.
    pub seen: bool,
    /// The line's i18n key (empty for a line og.story.say said).
    pub key: String,
    /// The arguments it was resolved with (evaluated when it was shown).
    pub args: WireValue,
    /// The line, resolved in the active locale; a line og.story.say said, as it was given.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets. The character span covers the full Speaker: prefix, including its whitespace.
    pub spans: List<TextSpan>,
    /// Its voice clip's asset path (empty: none). og.story plays it on its own entity (an og.AudioSource on AudioBus.voice) from the tick after the line is shown, and stops it when the line moves on. A speaker with a cast entity is heard there: the voice is spatial and follows the entity.
    pub voice: String,
    /// The voice's length in ticks (0: no voice, or one that did not load).
    pub voiceTicks: u32,
    /// Ticks of the voice still to play: voiceTicks until it starts, 0 once it has ended (advance then, for auto-advance).
    pub voiceTicksLeft: u32,
    /// Who says it.
    pub speaker: SpeakerView,
    /// The camera shot it is shown in: its `shot`, else its node's (a virtual camera's entity name or a cast role); empty: none. While it shows, og.story makes that og.VirtualCamera og.CameraBrain.solo, and hands the game's own solo back when no line has a shot.
    pub shot: String,
    /// The choices, when it waits on them; empty while a line waits for og.story.advance.
    pub choices: List<ChoiceView>,
    /// The choice timer, while it runs.
    pub timer: Option<TimerView>,
    /// The last active check this conversation rolled.
    pub lastCheck: Option<RollView>,
    /// It holds on entering its node (StartDesc.hold): og.story.advance runs the node; no line and no choices are shown until then.
    pub held: bool,
    /// The conversation has ended (the view keeps its last line).
    pub ended: bool,
}

/// The choice made while a line was shown.
pub struct ChosenView {
    /// Its ChoiceView.index.
    pub index: u32,
    /// Its text, resolved in the active locale.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets.
    pub spans: List<TextSpan>,
}

/// A choice in a dialogue's graph.
pub struct GraphChoice {
    /// Its ChoiceView.index.
    pub index: u32,
    /// Its id within the node.
    pub id: String,
    /// Its i18n key.
    pub key: String,
    /// Its hashtags, as ChoiceView.tags.
    pub tags: WireValue,
    /// The nodes it may lead to: every node its body may jump to, through a check's #fail too.
    pub to: List<String>,
}

/// A node in a dialogue's graph.
pub struct GraphNode {
    /// Its title.
    pub title: String,
    /// Its normalized metadata, `{ title: "kitchen", "og-flow": "base/segments/kitchen" }`.
    pub headers: WireValue,
    /// Its choices, in order (hidden ones too).
    pub choices: List<GraphChoice>,
    /// The nodes its own steps may jump to, every branch of its conditions counted (a choice's leads are its own).
    pub to: List<String>,
}

/// A line of a conversation's backlog.
pub struct StoryLine {
    /// Its DialogueView.seq.
    pub seq: u32,
    /// Its node.
    pub node: String,
    /// Who said it.
    pub speaker: SpeakerView,
    /// Its i18n key.
    pub key: String,
    /// Its arguments.
    pub args: WireValue,
    /// The line, resolved in the active locale.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets.
    pub spans: List<TextSpan>,
    /// Its voice clip (empty: none).
    pub voice: String,
    /// It had been read before it was shown.
    pub seen: bool,
    /// The choice made on it, if any.
    pub chosen: Option<ChosenView>,
}

/// A line the game says itself (a generated reply, a rule's response): shown as it is, outside any dialogue.
#[og::desc]
pub struct SayDesc {
    /// The speaker's id: SpeakerView.id and name, and its key in `cast`.
    pub speaker: String,
    /// The line, as shown: not looked up in og.i18n.
    pub text: String,
    /// SpeakerView.expression, and the morph target held on the speaker's face (StartDesc.cast).
    pub expression: String,
    /// A voice clip's asset path (empty: none), played as a dialogue line's.
    pub voice: String,
    /// The camera shot it is shown in (DialogueView.shot); empty: none.
    pub shot: String,
    /// Speaker ids to the entities playing them, added to the conversation's cast.
    pub cast: WireValue,
}

/// A bark to ask for.
#[og::desc]
pub struct BarkDesc {
    /// Who barks: its og.story.barks entry, `self.` in the bark's conditions and arguments.
    pub entity: Entity,
    /// The topic: one of the bark's `topic`s, such as idle or alarm.
    pub topic: String,
    /// Only this dialogue's barks (empty: every loaded dialogue's).
    pub dialogue: String,
}

/// An entity that barks on its own.
#[og::desc]
pub struct AmbientDesc {
    /// Who barks.
    pub entity: Entity,
    /// The topic it asks for.
    pub topic: String,
    /// Only this dialogue's barks (empty: any).
    pub dialogue: String,
    /// Ticks between asks (0 stops it).
    #[og::default(600)]
    pub everyTicks: u32,
    /// Up to this many ticks more each time, drawn on the story's stream.
    pub jitterTicks: u32,
}

/// A bark being said.
pub struct BarkView {
    /// Who says it.
    pub entity: Entity,
    /// Its dialogue (empty for one og.story.sayBark said).
    pub dialogue: String,
    /// Its id (`dynamic` for one og.story.sayBark said).
    pub bark: String,
    /// The line's number: a new number is a new bark.
    pub seq: u32,
    /// The line's i18n key.
    pub key: String,
    /// The arguments it was resolved with (evaluated when it was said, world reads included).
    pub args: WireValue,
    /// The line, resolved in the active locale.
    pub text: String,
    /// Localized Yarn attributes in Unicode scalar offsets.
    pub spans: List<TextSpan>,
    /// The bark's speaker (entity: who says it).
    pub speaker: SpeakerView,
    /// Its voice clip (empty: none), played as a conversation's.
    pub voice: String,
    /// Ticks of its voice still to play.
    pub voiceTicksLeft: u32,
    /// Ticks it still shows.
    pub ticksLeft: u32,
    /// Its priority: only a higher one interrupts it.
    pub priority: i32,
}

/// Where a quest's objective is, for the map, compass and tracker.
#[og::desc]
pub struct MarkerDesc {
    /// An entity to point at (0: none).
    pub entity: Entity,
    /// A point to point at, when there is no entity.
    #[og::unit(m)]
    pub position: Vector3,
}

/// Where a quest points: the marker og.story.mark set, else the current stage's first undone objective's `marker`.
pub struct MarkerView {
    /// An entity (0: none).
    pub entity: Entity,
    /// A point.
    #[og::unit(m)]
    pub position: Vector3,
}

/// A quest's reward.
pub struct RewardView {
    /// Its name, resolved in the active locale.
    pub name: String,
    /// How many.
    pub amount: f64,
    /// Its image's asset path (empty: none).
    pub image: String,
    /// The game's rarity word (empty: none).
    pub rarity: String,
}

/// An objective of a quest's current stage.
pub struct ObjectiveView {
    /// Its id.
    pub id: String,
    /// Its text, resolved in the active locale with `count` and `target` among its arguments.
    pub text: String,
    /// Counted so far.
    pub count: u32,
    /// Counts needed.
    pub target: u32,
    /// count reached target.
    pub done: bool,
    /// Left undone when the quest failed.
    pub failed: bool,
    /// Not needed to finish the stage.
    pub optional: bool,
    /// Not revealed yet: declared hidden and not yet counted (the log leaves it out or shows ???).
    pub hidden: bool,
}

/// A quest as a quest log shows it.
pub struct QuestView {
    /// Its id.
    pub id: String,
    /// Its title, resolved in the active locale.
    pub title: String,
    /// The current stage's summary, else the quest's, resolved.
    pub summary: String,
    /// main, side, daily... (the log's tabs).
    pub category: String,
    /// The current stage's id.
    pub stage: String,
    /// active, completed or failed.
    pub status: String,
    /// Shown in the HUD tracker, a QuestTracker (og.story.track; the first quest started is tracked).
    pub tracked: bool,
    /// Not looked at since it started (og.story.markSeen clears it).
    pub isNew: bool,
    /// Changed since it was last looked at (og.story.markSeen clears it).
    pub updated: bool,
    /// The tick it last changed (sort the log by recent).
    pub updatedTick: u32,
    /// Who gave it, resolved (empty: nobody).
    pub giver: String,
    /// Where it is, resolved (empty: nowhere).
    pub region: String,
    /// Where it points now.
    pub marker: Option<MarkerView>,
    /// Its rewards.
    pub rewards: List<RewardView>,
    /// The current stage's objectives.
    pub objectives: List<ObjectiveView>,
}

/// A cooked file.dialogue or file.quest asset. Loading again replaces it; stable ids preserve the conversation at its next step. The first load registers og.Story and its events, so call it in setup: inside a system it is refused until one load has run outside one.
#[og::returns("Refused for a path that is not a cooked dialogue or quest.")]
pub fn load(
    /// The world.
    world: World,
    /// The canonical asset, such as `base/story/smith`.
    path: String,
) -> Result<StoryAsset> {
}

/// Start a conversation: it runs to its first line (or its choices) now, and og.DialogueShown is sent the next tick. Several may run at once.
#[og::returns(
    "The conversation, or why not: an unloaded dialogue, an unknown node, speaker or variable."
)]
pub fn start(
    /// The world.
    world: World,
    /// The dialogue, and optionally the node, cast and starting variables.
    desc: StartDesc,
) -> Result<u32> {
}

/// The current dialogue line and choices, with text and markup spans resolved in the active locale.
#[og::aliases("dialogue line, conversation, dialog box, Yarn Spinner, Ink, line and choices")]
#[og::returns("Null for a conversation that does not exist (never started, or stopped).")]
pub fn view(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> Option<DialogueView> {
}

/// A loaded dialogue's nodes and where each may lead, read from the dialogue, not a conversation: a flowchart, a check that every ending is reachable, the segments to warm before a choice.
#[og::aliases("flowchart, story graph, branching map, node graph, route map")]
#[og::returns("Refused for a dialogue that is not loaded.")]
pub fn graph(
    /// The world.
    world: World,
    /// The dialogue's name (StoryAsset.name).
    dialogue: String,
) -> Result<List<GraphNode>> {
}

/// A conversation's lines so far, oldest first, with the choice made on each (a VN backlog; the `Backlog` control draws it).
#[og::returns("Empty for an unknown conversation.")]
pub fn history(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> List<StoryLine> {
}

/// The conversations that exist (started and not stopped), oldest first.
pub fn conversations(
    /// The world.
    world: World,
) -> List<u32> {
}

/// Move a conversation past its line: it runs to the next line, its choices or its end.
#[og::returns("Refused while it waits on choices, after it ended, or for an unknown conversation.")]
pub fn advance(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> Result<Void> {
}

/// Take a choice: an active check rolls (og.DialogueCheck), then its indented Yarn body runs, or #fail redirects a missed roll. A settled choice is not executed again on restore.
#[og::returns(
    "Refused for a hidden or disabled choice, a conversation showing a line, or an unknown one."
)]
pub fn choose(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
    /// ChoiceView.index, or 4294967295 for Yarn NoOptionSelected: continue past the option group without selecting an option.
    index: u32,
) -> Result<Void> {
}

/// End a conversation now (og.DialogueEnded if it was running) and forget it. An ended conversation stays viewable until it is stopped.
#[og::returns("False for an unknown conversation.")]
pub fn stop(
    /// The world.
    world: World,
    /// The conversation.
    conversation: u32,
) -> bool {
}

/// Ask an entity to bark a line of a topic: at the og.story system's next run, of that topic's barks whose `when` holds (it may read the world: `self.Health.hp`, `Game.alarm`, and og.play's facts as `fact.alarm` or the entity's own as `self.fact.mood`) and whose cooldowns are over, the highest priority is said, ties drawn by weight on the story's stream; og.BarkSaid follows. Nothing is said when none qualifies, or the entity is saying a bark of equal or higher priority.
#[og::returns("Refused for a topic no loaded dialogue has.")]
pub fn bark(
    /// The world.
    world: World,
    /// Who and which topic.
    desc: BarkDesc,
) -> Result<Void> {
}

/// Let an entity bark a topic on its own, every `everyTicks` ticks (and up to `jitterTicks` more), as og.story.bark would; `everyTicks` 0 stops it. In saves; a despawned entity stops.
#[og::aliases("idle barks, ambient dialogue, chatter, random lines, background banter")]
#[og::returns("Refused for a topic no loaded dialogue has.")]
pub fn ambient(
    /// The world.
    world: World,
    /// Who, which topic and how often.
    desc: AmbientDesc,
) -> Result<Void> {
}

/// Show a line the game wrote itself, in a conversation of its own: og.DialogueShown follows, og.story.view shows it and og.story.advance ends the conversation (og.DialogueEnded). Saved with the story as any line.
#[og::aliases("dynamic dialogue, generated line, LLM reply, runtime dialogue, procedural line")]
#[og::returns("The conversation. Refused for an empty text, a conversation that is none, runs a dialogue or ended, or, inside a system, before any og.story.load or og.story.say outside one; a line with a `shot` also before one outside a system had a shot (it grants og.story the virtual cameras).")]
pub fn say(
    /// The world.
    world: World,
    /// The conversation to say it in: one a previous og.story.say returned, or 0 for a new one.
    conversation: u32,
    /// The speaker, the line and its staging.
    desc: SayDesc,
) -> Result<u32> {
}

/// Make an entity say a line of the game's own as a bark, now: it replaces what the entity was saying, shows in og.story.barks and sends og.BarkSaid at og.story's next run, and stays for `durationTicks` from that run, so the event finds it. A bark of priority above 0 interrupts it; an entity despawned before that run says nothing.
#[og::returns("Refused for entity 0, an empty text, or, inside a system, before any og.story.load or og.story.say outside one.")]
pub fn sayBark(
    /// The world.
    world: World,
    /// Who says it.
    entity: Entity,
    /// The line, as shown.
    text: String,
    /// Ticks it shows (default: three seconds of ticks).
    #[og::optional]
    durationTicks: u32,
) -> Result<Void> {
}

/// The response of the most specific og.play rule that matches a concept for a speaker (its facts over the global ones), as og.play.ruleMatch finds it: a line to og.story.say.
#[og::returns("Null when no rule matches.")]
pub fn respond(
    /// The world.
    world: World,
    /// The speaker whose facts the rules read (0: the global facts only).
    speaker: Entity,
    /// The concept to answer, such as greet or seeEnemy.
    concept: String,
) -> Option<String> {
}

/// The barks being said, by entity: draw each over its entity (a speech bubble) until it ends.
pub fn barks(
    /// The world.
    world: World,
) -> List<BarkView> {
}

/// A story variable (a `global` of any loaded dialogue or quest): its value, else its declared default.
#[og::returns("A number, a boolean, a string, or null for one nothing declares.")]
pub fn get(
    /// The world.
    world: World,
    /// The variable.
    name: String,
) -> WireValue {
}

/// Set a story variable; quests whose conditions now hold advance.
#[og::returns("Refused for another kind of value or a world without a loaded story.")]
pub fn set(
    /// The world.
    world: World,
    /// The variable.
    name: String,
    /// A number, a boolean or a string.
    value: WireValue,
) -> Result<Void> {
}

/// A new playthrough: the story's variables, seen nodes, conversations and quests are cleared. Lines read stay read (DialogueView.seen), so a second playthrough can skip them.
pub fn reset(
    /// The world.
    world: World,
) {
}

/// Start a loaded quest at its first stage.
#[og::aliases("begin quest, accept quest, quest start")]
#[og::returns("False when it had started before. Refused for a quest not loaded.")]
pub fn startQuest(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
) -> Result<bool> {
}

/// Count toward an objective of an active quest's current stage (a wolf killed, a herb picked); the stage advances when its objectives are done.
#[og::returns("False when the quest is not active or its stage has no such objective.")]
pub fn progress(
    /// The world.
    world: World,
    /// The quest's id.
    quest: String,
    /// The objective's id.
    objective: String,
    /// How many (default 1).
    #[og::optional]
    amount: u32,
) -> bool {
}

/// Move an active quest to a stage, its counts cleared.
#[og::returns(
    "False when it is not active or already there. Refused for an unknown quest or stage."
)]
pub fn setStage(
    /// The world.
    world: World,
    /// The quest's id.
    quest: String,
    /// The stage's id.
    stage: String,
) -> Result<bool> {
}

/// Complete an active quest now.
#[og::returns("False when it is not active. Refused for a quest not loaded.")]
pub fn completeQuest(
    /// The world.
    world: World,
    /// The quest's id.
    quest: String,
) -> Result<bool> {
}

/// Fail an active quest now: its undone objectives are marked failed.
#[og::returns("False when it is not active. Refused for a quest not loaded.")]
pub fn failQuest(
    /// The world.
    world: World,
    /// The quest's id.
    quest: String,
) -> Result<bool> {
}

/// A started quest as the log shows it.
#[og::returns("Null for a quest not started.")]
pub fn quest(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
) -> Option<QuestView> {
}

/// Every started quest, in the order they started (a quest log).
pub fn quests(
    /// The world.
    world: World,
) -> List<QuestView> {
}

/// Show a quest in the HUD tracker (QuestTracker draws the quest whose `tracked` is set), or stop showing it.
#[og::returns("False for a quest not started.")]
pub fn track(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
    /// Tracked.
    on: bool,
) -> bool {
}

/// The player looked at a quest: clear QuestView.isNew and updated.
#[og::returns("False for a quest not started.")]
pub fn markSeen(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
) -> bool {
}

/// Point a quest at an entity or a point (the map, compass and tracker read QuestView.marker), over its objectives' own markers.
#[og::returns("False for a quest not started.")]
pub fn mark(
    /// The world.
    world: World,
    /// The quest's id.
    id: String,
    /// The entity or point; both zero clears it.
    desc: MarkerDesc,
) -> bool {
}
