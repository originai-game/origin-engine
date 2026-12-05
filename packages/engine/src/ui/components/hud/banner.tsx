import { Notification, NotificationStack } from "../base/notification";

export interface BannerProps {
  /** Its headline (Level up!). */
  title: string;
  /** A line under it; empty: none. */
  subtitle: string;
  /** Classes after the shared inline stack's own. */
  class?: string | undefined;
}

/**
 * Announces one big moment to the player (Level up!, Wave cleared) as a
 * headline with a line under it, from a title and subtitle. A call across
 * the scene with no plate: the headline in large HUD type
 * (white, one stroke under the fill and a soft shadow), a lit gold rule
 * under it and the line beneath in quieter HUD type. It rises in with the
 * reward sound; under reduced motion it fades in place.
 *
 * Also known as: announcement, splash text, level up text, title card, callout, big message, stage clear.
 */
export function Banner(props: BannerProps) {
  return (
    <NotificationStack inline class={props.class}>
      <Notification
        id="banner" presentation="announcement" title={props.title} description={props.subtitle}
        tone="accent" dismissal="none" swipeDismiss={false} sound="reward"
      />
    </NotificationStack>
  );
}

export const fixtures: Record<string, Partial<BannerProps>> = {
  default: {"title":"Level up!","subtitle":"Level 12"},
};
