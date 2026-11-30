import { Button } from "../../controls/button";
import { For, Icon, Scroll, Show, Text, View, packClass, t, type UiEvent } from "@origingame/engine/ui";
import "./shooter.en.strings.ts";

export interface LoadoutCategory {
  id: string;
  /** An empty label takes the kit's string for the id (shooter.loadout.category.<id>). */
  label?: string;
}

export interface LoadoutSlot {
  id: string;
  /** A category's id. */
  category: string;
  /** What it is. */
  name: string;
  /** An icon of the style's atlas. */
  icon?: string;
  /** A short line under the name (ammunition, damage). */
  detail?: string;
  /** It is carried now. */
  equipped?: boolean;
  /** It cannot be chosen yet (shown with its cost). */
  locked?: boolean;
  /** Its cost text; empty is none. */
  cost?: string;
}

export interface LoadoutProps {
  class?: string;
  /** The page's heading; empty takes the kit's (shooter.loadout.title, Loadout). */
  title?: string;
  /** The slot groups in order. */
  categories?: ReadonlyArray<LoadoutCategory>;
  /** What can be carried. */
  slots?: ReadonlyArray<LoadoutSlot>;
  /** The slot id selected now (empty: none). */
  selected?: string;
  /** Choose a slot. */
  onSelect?: (e: UiEvent, id: string) => void;
  /** Equip. */
  onEquip?: (e: UiEvent, id: string) => void;
  /** Back. */
  onBack?: (e: UiEvent) => void;
}

/**
 * A loadout screen over the scene: the title in large condensed capitals,
 * a category's name over a rule, each item a cut plate of smoked glass
 * (the chosen one ringed in the accent and washed in it), Equipped on a
 * green tag, the price in gold; names wrap on whole words. Approximations:
 * the chosen wash is flat and keeps no rim, the Equipped tag's sheen is
 * dropped, the scroll fade at the list's foot is dropped, and the
 * safe-area padding and short-screen reflow are the caller's.
 */
export function Loadout(props: LoadoutProps) {
  const heading = () => (props.title ?? "") != "" ? props.title : t("shooter.loadout.title");
  const selected = () => (props.slots ?? []).find((s) => s.id == props.selected);
  const categoryLabel = (c: LoadoutCategory) => (c.label ?? "") != "" ? c.label : t(`shooter.loadout.category.${c.id}`);
  const KEY = "@Layout.content pointer-coarse:hidden text-xl leading-none";
  const BUTTON = `flex-row items-center justify-center gap-x-1 px-4 min-w-26.25 text-caption font-bold tracking-label uppercase bg-raised-lo hover:bg-raised-hover-lo disabled:opacity-dim @max-reflow/loadout-body:@Layout.action ${packClass("Button", "plate")}`;
  return (
    <View class={`@Layout.pane @container/loadout-body flex-col w-full h-full max-w-full gap-y-4 ${packClass("Panel", "frame")} ${props.class ?? ""}`} role="group" label={heading()}>
      <Text class="max-w-full text-display-xl leading-none font-bold uppercase tracking-sm @max-reflow/loadout-body:text-display-sm">{heading()}</Text>
      <View class="@Layout.fill flex-col gap-y-4">
        <Scroll class="@Layout.viewport w-full" contentClass="@Layout.content w-full pe-4">
          <View class="flex-row flex-wrap gap-x-4 gap-y-4 content-start">
          <For each={props.categories ?? []} key={(c) => c.id}>
            {(c) => (
              <View class="group/cat w-63 @Layout.viewport flex-col" label={categoryLabel(c())}>
                <Text class="w-full pb-1 border-b border-border text-xs leading-snug font-semibold tracking-label uppercase">{categoryLabel(c())}</Text>
                <View class="flex-col gap-y-1 pt-2">
                  <For each={(props.slots ?? []).filter((s) => s.category == c().id)} key={(s) => s.id}>
                    {(s) => (
                      <Button
                        class={`group/item flex-row items-center gap-x-3 w-full min-h-control py-2 px-3 hover:bg-surface-hover ${s().id == props.selected ? packClass("Row", "frame", "selected") : packClass("Row", "frame")} data-selected:inset-ring-regular data-selected:inset-ring-hud-accent disabled:opacity-100 disabled:text-fg-muted transition duration-control`}
                        variant="ghost"
                        label={s().name}
                        pressed={s().id == props.selected}
                        disabled={s().locked}
                        onPress={(e) => props.onSelect?.(e, s().id)}
                        data-selected={s().id == props.selected}
                        data-locked={s().locked === true}
                      >
                        <Icon class="@Layout.content size-icon-lg text-fg group-data-locked/item:text-fg-muted" name={s().locked ? "lock" : s().icon ?? ""} />
                        <View class="@Layout.fill flex-col items-start gap-y-0.25">
                          <Text class="w-full text-start text-reading leading-tight font-bold text-fg">{s().name}</Text>
                          <Show when={(s().detail ?? "") != "" || s().equipped}>
                            <View class="flex-row flex-wrap items-center gap-x-1 gap-y-0.25">
                              <Show when={(s().detail ?? "") != ""}>
                                <Text class="text-start text-caption font-semibold whitespace-nowrap text-fg-muted">{s().detail}</Text>
                              </Show>
                              <Show when={s().equipped}>
                                <Text class={` py-0 px-1 text-xs leading-normal font-bold tracking-label uppercase text-success-fg rounded-control bg-success`}>
                                  {t("shooter.loadout.equipped")}
                                </Text>
                              </Show>
                            </View>
                          </Show>
                        </View>
                        <Show when={(s().cost ?? "") != ""}>
                          <View class="@Layout.content flex-row items-center gap-x-1">
                            <Icon class="@Layout.content size-icon-sm text-gold group-data-locked/item:text-fg-muted" name="coin" />
                            <Text class="text-base font-bold tabular-nums whitespace-nowrap text-accent-ink group-data-locked/item:text-fg-muted">{s().cost}</Text>
                          </View>
                        </Show>
                      </Button>
                    )}
                  </For>
                </View>
              </View>
            )}
          </For>
          <Show when={(props.slots ?? []).length == 0}>
            <Text class="text-base text-fg-muted">{t("shooter.loadout.empty")}</Text>
          </Show>
          </View>
        </Scroll>
        <View class="flex-row flex-wrap justify-end gap-x-2 gap-y-2">
          <Button class={BUTTON} variant="neutral" label={t("shooter.loadout.back")} onPress={(e) => props.onBack?.(e)}>
            <Text class={KEY} glyph="back" />
            <Text>{t("shooter.loadout.back")}</Text>
          </Button>
          <Show when={selected()}>
            <Button
              class={`flex-row items-center justify-center gap-x-1 px-4 min-w-26.25 text-caption font-bold tracking-label uppercase text-accent-fg bg-accent disabled:opacity-dim @max-reflow/loadout-body:@Layout.action `}
              variant={"primary"}
              label={t("shooter.loadout.equip")}
              disabled={selected()?.locked || selected()?.equipped}
              onPress={(e) => props.onEquip?.(e, props.selected ?? "")}
            >
              <Text class={KEY} glyph="details" />
              <Text>{t("shooter.loadout.equip")}</Text>
            </Button>
          </Show>
        </View>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<LoadoutProps>> = {
  default: {"title":"","selected":"strider","categories":[{"id":"primary","label":""},{"id":"secondary","label":""},{"id":"melee","label":""}],"slots":[{"id":"strider","category":"primary","name":"Strider AR","icon":"sword","detail":"25 / 75","equipped":true,"locked":false,"cost":"2,900"},{"id":"halcyon","category":"primary","name":"Halcyon","icon":"sword","detail":"30 / 90","equipped":false,"locked":false,"cost":"2,900"},{"id":"pike","category":"primary","name":"Pike .50","icon":"sword","detail":"5 / 10","equipped":false,"locked":true,"cost":"4,700"},{"id":"wren","category":"secondary","name":"Wren Pistol","icon":"bolt","detail":"15 / 45","equipped":true,"locked":false,"cost":"500"},{"id":"knife","category":"melee","name":"Field Knife","icon":"sword","detail":"","equipped":true,"locked":false,"cost":""}]},
};
