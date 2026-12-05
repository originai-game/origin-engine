import { For } from "@origingame/engine/ui";
import type { Texture } from "@origingame/engine";
import { Notification, NotificationStack } from "../base/notification";

export type BannerTone = "neutral" | "accent" | "success" | "warn" | "danger" | "epic" | "legendary";

export interface BannerItem {
  /** A stable id; a new id enters, a removed one leaves. */
  id: string;
  /** A texture (og.load.texture); 0 or absent draws `glyph` instead. */
  icon?: Texture | 0;
  /** An icon of the atlas, drawn when `icon` is 0 or absent; with neither, the banner keeps an empty socket. */
  glyph?: string;
  /** The small line above the title (Achievement unlocked, New quest); empty hides it. */
  kicker?: string;
  /** The banner's headline. */
  title: string;
  /** A line under the title; empty hides it. */
  subtitle?: string;
  /** The kicker's and icon's colour: neutral, accent, success, warn, danger, epic or legendary. Default accent. */
  tone?: BannerTone;
  /** Set while the banner plays its exit, before the game removes it. Default false. */
  leaving?: boolean;
}

export interface BannerQueueProps {
  /** The banners showing, oldest first; the game owns timing and the queue's length. */
  items?: ReadonlyArray<BannerItem> | undefined;
  /** Play the unlock cue as each banner enters. Default true. */
  sound?: boolean | undefined;
  /** Classes after its own (a placement). */
  class?: string | undefined;
}

/**
 * Announces achievements, level-ups, new quests and rare drops to the
 * player as a queue of banners, from the game's list of items. A stack of
 * non-blocking banners at the top centre of the screen. Each keyed item enters with
 * the unlock cue and plays its exit while `leaving`; the game decides when
 * each one arrives and goes. The stack never takes input. Each banner is
 * dressed by the shared `Notification` pack slots' banner presentation.
 *
 * Also known as: achievement popup, achievement toast, unlock banner, notification queue, quest banner, level up banner, toast stack.
 */
export function BannerQueue(props: BannerQueueProps) {
  return (
    <NotificationStack class={props.class}>
      <For each={props.items ?? []} key={(item) => item.id}>
        {(item) => (
          <Notification
            id={item().id} presentation="banner" title={item().title}
            description={item().subtitle} kicker={item().kicker}
            icon={item().icon} glyph={item().glyph} tone={item().tone ?? "accent"}
            leaving={item().leaving} dismissal="none" swipeDismiss={false}
            sound={props.sound === false ? false : "unlock"}
          />
        )}
      </For>
    </NotificationStack>
  );
}

export const ground = "world";

export const fixtures: Record<string, Partial<BannerQueueProps>> = {
  default: { items: [{ id: "a", glyph: "trophy", kicker: "Achievement unlocked", title: "First Blood", subtitle: "Defeat your first foe", tone: "legendary" }] },
  stack: {
    items: [
      { id: "a", glyph: "flag", kicker: "New quest", title: "The Drowned Abbey", tone: "accent" },
      { id: "b", glyph: "star", kicker: "Level up", title: "Level 12", subtitle: "2 skill points", tone: "success" },
      { id: "c", glyph: "gem", kicker: "Epic drop", title: "Tidecaller's Mantle", tone: "epic", leaving: true },
    ],
  },
  long: { items: [{ id: "a", glyph: "trophy", kicker: "Achievement unlocked after a very long time", title: "Keeper of the Seventh Bell beneath the Mere, Last of the Tidebound Choir", subtitle: "Ring every bell in the abbey before the tide turns", tone: "legendary" }] },
};
