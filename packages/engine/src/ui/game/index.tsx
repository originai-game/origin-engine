// Tier 3 (@origingame/engine/ui/game): cross-genre game HUD, world anchors, panels, system & flow screens.
// Genre-specialized recipes (LapHud, VehicleTelemetry, TrackMap, Judgement, LaneKeys, BattleCommands,
// ProductionQueue, UnitSelection, TacticalMap, SkillTreePanel, CharacterSheet, PassTrack) live in
// `templates/ui-recipes/` and are installed on demand via `og add ui <recipe>`.

// Base game displays
export { Avatar } from "../components/base/avatar";
export { Card } from "../components/base/card";
export { Currency } from "../components/base/currency";
export { EmptyState } from "../components/base/empty-state";
export { ErrorState } from "../components/base/error-state";
export { GameTile, type GameTileProps, type GameTileRarity, type GameTileSize } from "../components/base/game-tile";
export { Notification, NotificationStack } from "../components/base/notification";
export { Pips } from "../components/base/pips";
export { Spinner, type SpinnerProps, type SpinnerSize } from "../components/base/spinner";
export { Wordmark, type WordmarkProps } from "../components/base/wordmark";

// Card primitives
export { CardFace } from "../components/card/face";
export { CardHand } from "../components/card/hand";
export { CardPiles } from "../components/card/piles";

// Cross-genre HUD & bars
export { AbilityBar } from "../components/hud/ability-bar";
export { AbilitySlot } from "../components/hud/ability-slot";
export { ActionButton } from "../components/hud/action-button";
export { ActionHints } from "../components/hud/action-hints";
export { AmmoCounter } from "../components/hud/ammo-counter";
export { Banner } from "../components/hud/banner";
export { BannerQueue, type BannerItem, type BannerQueueProps, type BannerTone } from "../components/hud/banner-queue";
export { HudBar } from "../components/hud/bar";
export { BossBar } from "../components/hud/boss-bar";
export { CastBar, type CastBarProps } from "../components/hud/cast-bar";
export { Celebration } from "../components/hud/celebration";
export { Collect, type CollectItem } from "../components/hud/collect";
export { CombatLog } from "../components/hud/combat-log";
export { Combo } from "../components/hud/combo";
export { CommandCard } from "../components/hud/command-card";
export { Cooldown } from "../components/hud/cooldown";
export { Crosshair } from "../components/hud/crosshair";
export { DamageDirection } from "../components/hud/damage-direction";
export { DamageNumbers, formatWorldPoint, type DamageHit } from "../components/hud/damage-numbers";
export { Flourish } from "../components/hud/flourish";
export { HeroButton } from "../components/hud/hero-button";
export { HitFeedback } from "../components/hud/hit-feedback";
export { HoldButton } from "../components/hud/hold-button";
export { HudCounter, HudDivider, HudGround, HudLabel, HudPlate, type HudPlateAccent, type HudPlateProps, type HudPlateTone, type HudPlateVariant } from "../components/hud/hud-plate";
export { HudTimer } from "../components/hud/hud-timer";
export { Killfeed } from "../components/hud/killfeed";
export { ObjectiveList } from "../components/hud/objective-list";
export { OrbMeter } from "../components/hud/orb-meter";
export { PartyFrames } from "../components/hud/party-frames";
export { PickupFeed } from "../components/hud/pickup-feed";
export { PlaceCard } from "../components/hud/place-card";
export { ProgressRing } from "../components/hud/progress-ring";
export { QtePrompt } from "../components/hud/qte-prompt";
export { QuestTracker } from "../components/hud/quest-tracker";
export { RadialMenu } from "../components/hud/radial-menu";
export { RadialMeter } from "../components/hud/radial-meter";
export { RoundHud } from "../components/hud/round-hud";
export { StarBar } from "../components/hud/star-bar";
export { StatBar } from "../components/hud/stat-bar";
export { StatusGrid } from "../components/hud/status-grid";
export { Subtitles, type SubtitleCaption, type SubtitlesProps } from "../components/hud/subtitles";
export { TargetFrame } from "../components/hud/target-frame";
export { TouchControls } from "../components/hud/touch-controls";
export { TurnOrder } from "../components/hud/turn-order";
export { VitalsPanel } from "../components/hud/vitals-panel";

// World-anchored HUD & maps
export { Compass } from "../components/world/compass";
export { InteractionPrompt } from "../components/world/interaction-prompt";
export { LockOn } from "../components/world/lock-on";
export { LootLabel } from "../components/world/loot-label";
export { MapRenderer } from "../components/world/map-renderer";
export { Minimap } from "../components/world/minimap";
export { MinimapView } from "../components/world/minimap-view";
export { Nameplate } from "../components/world/nameplate";
export { OverheadBars } from "../components/world/overhead-bars";
export { SpeechBubble } from "../components/world/speech-bubble";
export { Waypoint } from "../components/world/waypoint";
export { WorldMap } from "../components/world/world-map";

// Cross-genre game panels & dialogue
export { Achievements } from "../components/panels/achievements";
export { Chat } from "../components/panels/chat";
export { CodexPanel, type CodexCategory, type CodexDrop, type CodexEntry, type CodexPanelProps, type CodexStat } from "../components/panels/codex-panel";
export { Conversation } from "../components/panels/conversation";
export { ConversationBacklog } from "../components/panels/conversation-backlog";
export { CraftingPanel } from "../components/panels/crafting-panel";
export { DailyQuests } from "../components/panels/daily-quests";
export { DailyRewards } from "../components/panels/daily-rewards";
export { Friends } from "../components/panels/friends";
export { Inbox } from "../components/panels/inbox";
export { InventoryPanel, type InventoryItem, type InventoryLoadoutSlot, type InventoryPanelProps, type InventorySortKey } from "../components/panels/inventory-panel";
export { ItemCard, ItemDelta } from "../components/panels/item-card";
export { LevelPath } from "../components/panels/level-path";
export { Loadout } from "../components/panels/loadout";
export { Lobby } from "../components/panels/lobby";
export { LootWindow } from "../components/panels/loot-window";
export { News } from "../components/panels/news";
export { NodeGraph, type NodeGraphProps } from "../components/panels/node-graph";
export { PlayerCard } from "../components/panels/player-card";
export { Profile } from "../components/panels/profile";
export { QuestJournal, type QuestJournalEntry, type QuestJournalGroup, type QuestJournalProps } from "../components/panels/quest-journal";
export { Reveal } from "../components/panels/reveal";
export { Scoreboard } from "../components/panels/scoreboard";
export { Shop } from "../components/panels/shop";
export { ShopConfirm } from "../components/panels/shop-confirm";
export { TooltipCard } from "../components/panels/tooltip-card";

// Interactive film / flow screens
export { FlowChaptersPanel, type FlowChaptersPanelProps } from "../components/flow/flow-chapters";
export { FlowChoices, type FlowChoicesProps, type VideoBox } from "../components/flow/flow-choices";
export { FlowChartPanel, type FlowChartPanelProps } from "../components/flow/flow-chart";
export { FlowGalleryPanel, type FlowGalleryPanelProps } from "../components/flow/flow-gallery";
export { FlowPicture, FlowScreen, computeVideoBox, type FlowPictureProps, type FlowScreenProps } from "../components/flow/flow-screen";

// System screens
export { ControlsPanel, type ControlsBinding, type ControlsDevice, type ControlsPanelProps } from "../components/system/controls";
export { CreditsPanel, type CreditsPanelProps } from "../components/system/credits";
export { LoadingPanel, type LoadingPanelProps } from "../components/system/loading";
export { SaveLoadPanel, type SaveLoadPanelProps } from "../components/system/save-load";
export { SettingsPanel, type SettingsEntry, type SettingsPanelProps } from "../components/system/settings";
