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
 * A call across the scene with no plate: the headline in large HUD type
 * (white, one stroke under the fill and a soft shadow), a lit gold rule
 * under it and the line beneath in quieter HUD type. It rises in with the
 * reward sound; under reduced motion it fades in place.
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
