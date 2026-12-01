import type { Texture } from "@origingame/engine";
import { Icon, Image, Show, Text, View, formatNumber, packClass, t } from "@origingame/engine/ui";
import { Badge, type BadgeTone } from "../../controls/badge";
import { Spinner } from "./spinner";
import "./avatar.en.strings.ts";

export interface AvatarProps {
  class?: string;
  /** The displayed and accessible name; empty uses the localized unnamed-player label. */
  name?: string;
  /** Shows the name caption; false keeps the accessible name for composition beside a heading. Default true. */
  showName?: boolean;
  /** A loaded portrait texture; without one the fallback icon shows. */
  portrait?: Texture | 0 | undefined;
  /** Fallback atlas icon when there is no portrait. Default "person". */
  icon?: string;
  /** Level badge; 0 hides it. Default 0. */
  level?: number;
  /** online, away, busy or offline; empty hides the presence row. It is shown in words as well as colour. */
  status?: string;
  /** The game's wording of presence; empty uses the standard status label. */
  statusText?: string;
  /** A frame key a pack selects through data-frame; the component imposes no decorative frame. */
  frame?: string;
  /** Portrait data is loading; shows a loading label and keeps the name and layout. Default false. */
  loading?: boolean;
}

function statusTone(status: string | undefined): BadgeTone {
  if (status === "online") return "success";
  if (status === "away") return "warn";
  if (status === "busy") return "danger";
  return "neutral";
}

function statusInk(status: string | undefined): string {
  if (status === "online") return "text-success";
  if (status === "away") return "text-warn";
  if (status === "busy") return "text-danger";
  return "text-fg-muted";
}

/**
 * A portrait in a pack-framed well (`Avatar.frame`): presence is a semantic
 * `<Badge dot>` on its rim and words under the name, and level is a `<Badge>`
 * across its foot.
 */
export function Avatar(props: AvatarProps) {
  return (
    <View
      class={`@Layout.content text-fg items-center w-art p-0 gap-1 disabled:text-fg-subtle ${props.class ?? ""}`}
      data-frame={props.frame || undefined}
      data-status={props.status || undefined}
      label={props.name || t("base.avatar.unnamed")}
      busy={props.loading ?? false}
    >
      <View class={`relative w-full aspect-square mb-1 gap-2 ${packClass("Avatar", "frame", "circle")}`}>
        <View class="@Layout.fill justify-center items-center gap-0 size-full rounded-capsule overflow-hidden">
          <Show
            when={props.loading ?? false}
            fallback={
              <Show
                when={props.portrait ?? 0}
                fallback={<Icon class="text-fg-muted size-14/25" name={props.icon ?? "person"} />}
              >
                <Image class="object-cover object-top size-full" src={props.portrait} />
              </Show>
            }
          >
            <View class="@Layout.fill justify-center items-center gap-2 size-full">
              <Spinner size="sm" name={t("base.avatar.loading")} />
            </View>
          </Show>
        </View>
        <Show when={props.frame}>
          <View class="absolute border-focus pointer-events-none inset-0 rounded-capsule border-thick" data-frame={props.frame} />
        </Show>
        <Show when={props.status && !(props.loading ?? false)}>
          <Badge
            dot
            tone={statusTone(props.status)}
            class="absolute top-1/50 end-1/50 size-icon-xs ring-regular ring-bg"
          />
        </Show>
        <Show when={(props.level ?? 0) > 0}>
          <Badge
            tone="neutral"
            label={t("base.avatar.level", { level: props.level ?? 0 })}
            class="absolute bottom-0 start-1/2 -translate-x-1/2 rtl:translate-x-1/2"
          >
            <Text class="tabular-nums">{formatNumber(props.level ?? 0)}</Text>
          </Badge>
        </Show>
      </View>
      <View class="items-center w-full gap-0">
        <Show when={props.showName ?? true}>
          <Text class="font-semibold text-caption text-fg text-center">
            {props.name || t("base.avatar.unnamed")}
          </Text>
        </Show>
        <Show
          when={props.loading ?? false}
          fallback={
            <Show when={props.status || props.statusText}>
              <Text class={`text-caption text-center ${statusInk(props.status)}`}>
                {props.statusText ||
                  (props.status === "online"
                    ? t("base.avatar.online")
                    : props.status === "away"
                      ? t("base.avatar.away")
                      : props.status === "busy"
                        ? t("base.avatar.busy")
                        : t("base.avatar.offline"))}
              </Text>
            </Show>
          }
        >
          <Text class="text-caption text-fg-muted text-center" role="status">
            {t("base.avatar.loading")}
          </Text>
        </Show>
      </View>
    </View>
  );
}

/** Where it belongs: a piece of a panel, drawn on the panel's ground and never straight over the scene; the gallery mounts it inside a panel's frame. */
export const ground = "panel" as const;

export const fixtures: Record<string, Partial<AvatarProps>> = {
  default: { name: "Brenna Vale", portrait: 0, icon: "person", level: 12, status: "online", statusText: "", frame: "", loading: false },
  away: { name: "Idris", level: 8, status: "away" },
  busy: { name: "Sela", status: "busy", frame: "veteran" },
  offline: { name: "Maren", status: "offline" },
  empty: {},
  loading: { name: "Loading companion", loading: true },
  captionless: { name: "Brenna Vale", showName: false, level: 12, status: "online" },
};
