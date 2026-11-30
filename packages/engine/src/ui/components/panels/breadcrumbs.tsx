import { For, Icon, Line, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import "./breadcrumbs.en.strings.ts";

export interface BreadcrumbsProps {
  /** Caller classes, applied last to the root. */
  class?: string;
  /** The crumbs, the current page last: each { id, label, icon, current }, current true on the last. */
  items: ReadonlyArray<{ id: string; label: string; icon: string; current: boolean }>;
  /** What a screen reader calls it; empty is Breadcrumb. */
  label: string;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * A trail in type: dim links, faint chevrons, the current page bold on a
 * lit underline. The trail wraps between crumbs, and a long current page
 * takes a line of its own and wraps between its words. Reports choose (a
 * crumb's key).
 */
export function Breadcrumbs(props: BreadcrumbsProps) {
  return (
    <View class={`@container/breadcrumbs-body @Layout.text w-full max-w-full ${packClass("Plate", "frame")} ${props.class ?? ""}`} role="navigation" label={props.label || t("component.breadcrumbs.name")}>
      <View class="flex-row flex-wrap items-center gap-y-0 gap-x-1 p-0" role="list">
        <For each={props.items} key={(crumb) => crumb.id}>
          {(crumb) => (
          <View class={`flex-row items-center max-w-full min-h-control-sm gap-1 pointer-coarse:min-h-control`} role="listitem" data-current={crumb().current}>
            <Show when={crumb().icon}>
              <Icon class={`text-fg-muted size-icon-sm @Layout.content`} name={crumb().icon} />
            </Show>
            <Show when={crumb().current} fallback={
                <>
                  <View class={`flex-row items-center justify-center gap-1 font-semibold text-reading leading-snug text-fg-muted hover:text-fg focus-visible:text-fg @Layout.text`} role="link" onPress={(e) => props.onChoose?.(e, crumb().id)}>
                    <Text class="@Layout.text">{crumb().label}</Text>
                  </View>
                  <Line class={`text-fg-subtle w-dot-lg h-icon-xxs @Layout.content rtl:-scale-x-100`} points={[2, 1, 6, 6, 2, 11]} viewBox="0 0 8 12" />
                </>
            }>
              <Text class={`text-fg pb-0.5 text-reading font-bold leading-snug tracking-normal normal-case border-b-regular border-hud-accent @Layout.text`} current={true}>
                {crumb().label}
              </Text>
            </Show>
          </View>
          )}
        </For>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<BreadcrumbsProps>> = {
  default: {"label":"","items":[{"id":"home","label":"Home","icon":"home","current":false},{"id":"armory","label":"Armory","icon":"","current":false},{"id":"swords","label":"Swords","icon":"","current":false},{"id":"ember","label":"Ember Blade","icon":"","current":true}]},
  long: {"label":"","items":[{"id":"home","label":"Home","icon":"home","current":false},{"id":"realm","label":"The Sunken Marches of the Ninth Realm","icon":"","current":false},{"id":"ember","label":"Ember Blade of the Colossus Bane and the Ashen Oath","icon":"","current":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Go back"} as const;
