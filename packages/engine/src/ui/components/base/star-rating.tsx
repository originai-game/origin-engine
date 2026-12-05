import { For, Icon, Show, View, packClass } from "@origingame/engine/ui";

export interface StarRatingProps {
  /** A keyed collection of { id, index (0 first), lit }: one star each; a lit star is earned and drawn filled. */
  stars: ReadonlyArray<{ id: string; index: number; lit: boolean }>;
  /** What it says to a screen reader (2 of 3 stars). */
  label: string;
  /** md (the default): icon-sized stars in a line. lg: a result's grade, art-sized stars with the middle of three raised and larger; the group compacts in a narrow container. */
  size?: "md" | "lg";
  /** Classes after the row's own (a placement, a margin). */
  class?: string | undefined;
}

/**
 * How many stars the player earned, such as a level's 3-star grade, from
 * `stars` (each lit or not) and a spoken `label`. A row of rating stars, each lit once it is earned: a gold star over its
 * own glow, stamping in one after another (delayed by the star's index);
 * an unearned one is a dark socket. lg is a result's grade with the middle
 * of three raised and larger.
 *
 * Also known as: stars, star grade, level rating, three stars, score stars, result stars.
 */
export function StarRating(props: StarRatingProps) {
  const lg = () => props.size === "lg";
  const centre = (index: number) => lg() && props.stars.length === 3 && index === 1;
  return (
    <View class={`@container/star-rating-body flex-row ${packClass("StarRating", "root")} p-0 gap-xs items-end data-size-lg:gap-sm ${props.class ?? ""}`} role="image" label={props.label} data-size-lg={lg()}>
      <For each={props.stars}>
        {(s) => (
        <View class={`relative size-lg data-size-lg:size-slot data-size-lg:@max-reflow/star-rating-body:size-icon-art data-centre:size-art data-centre:mb-md data-centre:@max-reflow/star-rating-body:size-slot data-centre:@max-reflow/star-rating-body:mb-sm ${packClass("StarRating", "cell", s().lit ? "lit" : undefined)}`} data-lit={s().lit} data-size-lg={lg() && !centre(s().index)} data-centre={centre(s().index)} style={{ animationDelay: `${(120 * (s().index))}ms` }}>
          <Show when={s().lit}>
            <View class={`absolute -inset-1/4 ${packClass("StarRating", "glow")}`} />
          </Show>
          <Icon class={`relative size-full ${packClass("StarRating", "star", s().lit ? "lit" : "dim")}`} name="star" />
        </View>
        )}
      </For>
    </View>
  );
}

export const fixtures: Record<string, Partial<StarRatingProps>> = {
  default: {"label":"2 of 3 stars","size":"lg","stars":[{"id":"1","index":0,"lit":true},{"id":"2","index":1,"lit":true},{"id":"3","index":2,"lit":false}]},
  none: {"label":"0 of 3 stars","stars":[{"id":"1","index":0,"lit":false},{"id":"2","index":1,"lit":false},{"id":"3","index":2,"lit":false}]},
  medium: {"label":"2 of 3 stars","size":"md","stars":[{"id":"1","index":0,"lit":true},{"id":"2","index":1,"lit":true},{"id":"3","index":2,"lit":false}]},
  all: {"label":"3 of 3 stars","stars":[{"id":"1","index":0,"lit":true},{"id":"2","index":1,"lit":true},{"id":"3","index":2,"lit":true}]},
};
