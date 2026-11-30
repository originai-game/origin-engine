import { Button } from "../../controls/button";
import { For, Icon, Show, Text, View, t, type UiEvent } from "@origingame/engine/ui";
import "./states.en.strings.ts";

export interface StepsProps {
  class?: string;
  /** Optional visible heading; the accessible fallback is Progress steps. */
  title?: string;
  /** Keyed { id, label, detail, number, state, disabled } rows. number is the game's formatted marker, state upcoming/current/done/error. The game chooses order and allowed navigation. Default []. */
  steps?: ReadonlyArray<{ id: string; label: string; detail?: string; number: string; state: string; disabled?: boolean }>;
  /** Stack steps vertically instead of a wrapping horizontal sequence. Default false. */
  column?: boolean;
  /** The choose event, with the row's key where it comes from a row. */
  onChoose?: (e: UiEvent, key?: string) => void;
}

/**
 * A rail of numbered marks: each step is a mark, the reach to the next
 * one (full once the step is done) and its words. It lies along a row
 * and stands up as a column where `column` asks or the container is
 * narrow.
 */
export function Steps(props: StepsProps) {
  return (
    <View class={`@container/steps-body @Layout.fill h-auto gap-2 ${props.class ?? ""}`}>
      <View class={`group/steps text-fg p-0 gap-3 disabled:text-fg-subtle`} label={props.title || t("base.steps.title")} data-column={(props.column ?? false)}>
        <Show when={props.title}>
          <Text class={`font-display text-base font-bold leading-tight text-fg`}>
            {props.title}
          </Text>
        </Show>
        <View class={`flex-row p-0 group-data-column/steps:flex-col @max-reflow/steps-body:flex-col`}>
          <Show when={(props.steps ?? []).length} fallback={<View class={`text-caption text-fg-muted `} role="status"><Text>{t("base.steps.empty")}</Text></View>}>
          <For each={(props.steps ?? [])}>
            {(step, i) => (
            <View class={`group/step flex-row @Layout.fill group-data-column/steps:@Layout.content @max-reflow/steps-body:@Layout.content`} data-last={i() === (props.steps ?? []).length - 1} data-state-done={(step().state) === 'done'} data-state-upcoming={(step().state) === 'upcoming'}>
              <Button class={`group/row text-fg transition duration-control items-start w-full min-h-control text-start p-2 rounded-control hover:bg-surface-hover hover:bg-none active:bg-raised-pressed active:bg-none data-selected:bg-transparent data-selected:bg-none data-selected:text-fg data-selected:shadow-none disabled:bg-transparent disabled:bg-none disabled:text-fg-subtle data-done:text-fg-subtle data-down:opacity-dim`} variant="ghost" disabled={step().disabled} current={(step().state === 'current' ? 'step' : null) != null} label={step().label} description={step().detail} onPress={(e) => props.onChoose?.(e, step().id)}>
                <View class="@Layout.grid self-start grid-cols-1 gap-y-2 gap-x-3 w-full group-data-column/steps:@Layout.labelled @max-reflow/steps-body:@Layout.labelled">
                  <View class="flex-row items-center gap-1 group-data-column/steps:flex-col @max-reflow/steps-body:flex-col">
                    <View class={`bg-accent text-accent-fg justify-center items-center gap-2 size-md rounded-capsule group-data-state-upcoming/step:border-border group-data-state-upcoming/step:bg-none group-data-state-upcoming/step:bg-tile group-data-state-upcoming/step:text-fg-muted group-data-state-upcoming/step:border data-tone-success:bg-none data-tone-success:bg-success data-tone-success:text-success-fg data-tone-danger:bg-none data-tone-danger:bg-danger data-tone-danger:text-danger-fg data-tone-primary:bg-none data-tone-primary:bg-accent data-tone-primary:text-accent-fg data-play-pop:animate-pop`} data-play-pop={(step().state === 'current' ? 'pop' : null) === "pop"} data-tone-success={(step().state === 'done' ? 'success' : step().state === 'error' ? 'danger' : step().state === 'current' ? 'primary' : null) === "success"} data-tone-danger={(step().state === 'done' ? 'success' : step().state === 'error' ? 'danger' : step().state === 'current' ? 'primary' : null) === "danger"} data-tone-primary={(step().state === 'done' ? 'success' : step().state === 'error' ? 'danger' : step().state === 'current' ? 'primary' : null) === "primary"}>
                      <Show when={step().state === 'done' || step().state === 'error'} fallback={
                          <Text>{step().number}</Text>
                      }>
                        <Icon class="size-icon-sm" name={step().state === 'done' ? 'check' : 'close'} />
                      </Show>
                    </View>
                    <View class={`flex-row bg-rim-soft @Layout.fill min-w-icon-xxs h-indicator -me-3 rounded-capsule overflow-hidden group-data-last/step:invisible group-data-column/steps:@Layout.text group-data-column/steps:h-auto group-data-column/steps:me-0 group-data-column/steps:flex-col group-data-column/steps:w-indicator group-data-column/steps:min-h-icon-xxs group-data-column/steps:-mb-3 @max-reflow/steps-body:@Layout.text @max-reflow/steps-body:h-auto @max-reflow/steps-body:me-0 @max-reflow/steps-body:flex-col @max-reflow/steps-body:w-indicator @max-reflow/steps-body:min-h-icon-xxs @max-reflow/steps-body:-mb-3`}>
                      <View class={`bg-success text-success @Layout.fill group-data-state-done/step:@Layout.fill`} />
                    </View>
                  </View>
                  <View class="gap-0.5">
                    <Text class={`text-caption text-fg-muted data-tone-success:text-success data-tone-danger:text-danger data-tone-primary:text-accent-ink`} data-tone-success={(step().state === 'done' ? 'success' : step().state === 'error' ? 'danger' : step().state === 'current' ? 'primary' : null) === "success"} data-tone-danger={(step().state === 'done' ? 'success' : step().state === 'error' ? 'danger' : step().state === 'current' ? 'primary' : null) === "danger"} data-tone-primary={(step().state === 'done' ? 'success' : step().state === 'error' ? 'danger' : step().state === 'current' ? 'primary' : null) === "primary"}>
                      {step().state === 'done' ? t("base.steps.done") : step().state === 'error' ? t("base.steps.error") : step().state === 'current' ? t("base.steps.current") : t("base.steps.upcoming")}
                    </Text>
                    <Text class={`font-semibold text-lg text-fg group-disabled/row:text-fg-subtle group-data-state-upcoming/step:text-fg-muted`}>
                      {step().label}
                    </Text>
                    <Show when={step().detail}>
                      <Text class={`text-caption text-fg-muted`}>
                        {step().detail}
                      </Text>
                    </Show>
                  </View>
                </View>
              </Button>
            </View>
            )}
          </For>
          </Show>
        </View>
      </View>
    </View>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<StepsProps>> = {
  default: {"title":"Prepare your expedition","steps":[{"id":"party","label":"Party","detail":"3 players ready","number":"1","state":"done","disabled":false},{"id":"route","label":"Route","detail":"Choose a destination","number":"2","state":"current","disabled":false},{"id":"launch","label":"Launch","detail":"Waiting for a route","number":"3","state":"upcoming","disabled":true}],"column":false},
  empty: {"steps":[]},
  column: {"title":"Prepare your expedition","column":true,"steps":[{"id":"party","label":"Party","detail":"3 players ready","number":"1","state":"done","disabled":false},{"id":"route","label":"Route","detail":"Choose a destination","number":"2","state":"current","disabled":false},{"id":"launch","label":"Launch","detail":"Waiting for a route","number":"3","state":"upcoming","disabled":true}]},
  error: {"steps":[{"id":"gear","label":"Equipment","number":"1","state":"done"},{"id":"network","label":"Connection","detail":"Reconnect to continue","number":"2","state":"error"},{"id":"ready","label":"Ready","number":"3","state":"upcoming","disabled":true}]},
  overflow: {"title":"An expedition across the northern territories","steps":[{"id":"one","label":"Choose your character and starting equipment","detail":"Every choice can be changed later in the lobby.","number":"1","state":"done"},{"id":"two","label":"Invite the rest of your expedition party","detail":"Waiting for players to accept their invitations.","number":"2","state":"current"},{"id":"three","label":"Confirm the expedition destination","number":"3","state":"upcoming","disabled":true}]},
};

/** The input actions it answers, with the label a hint shows for each. */
export const actions = {"choose":"Choose a step, by its stable key"} as const;
