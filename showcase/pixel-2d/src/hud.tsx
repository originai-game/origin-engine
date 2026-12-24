import { og } from "@origingame/engine";
import { Image, Show, Text, View, t, useRead, useRecord, useResource, useViewport } from "@origingame/engine/ui";
import { BossBar, IconMeter, InputGlyph, Opening, Plate, Progress, SafeFrame, TouchPause, VirtualJoystick } from "@origingame/engine/ui/controls";
import { Guardian, STATE } from "./arena.ts";
import { Embers } from "./pickups.ts";
import { pixel } from "./skin.ts";

/**
 * The runner's HUD: its lantern with the portrait, its hearts (its og.Health)
 * and dash charge (its dash og.Ability), the embers gathered, the guardian,
 * the use prompt while it focuses the lever, and the touch stick and buttons.
 */
export function PlatformerHud() {
  const health = useRecord("hero", og.Health);
  const dash = useRecord("0/dash", og.Ability);
  const focus = useRecord("hero", og.Interactor);
  const guardian = useResource(Guardian);
  const boss = useRecord("guardian", og.Health);
  const embers = useResource(Embers);
  const touch = useRead((world) => og.input.device(world) === "touch");
  const viewport = useViewport();
  const px = () => pixel(viewport());
  const narrow = () => viewport().width < 580;
  const dashReady = () => (dash()?.charges ?? 1) > 0;
  const charge = () => dashReady() ? 1 : (dash()?.rechargedTicks ?? 0) / Math.max(1, dash()?.rechargeTicks ?? 1);
  const button = (id: string, action: string, picture: string) => (
    <VirtualJoystick id={id} action={action} kind="button" label={t(`cavern.hint.${action}`)} class={`size-[${46 * px()}px]`}>
      <Image hidden src={`base/ui/skin/${picture}`} class="object-contain" style={{ width: `${20 * px()}px`, height: `${20 * px()}px` }} />
    </VirtualJoystick>
  );

  return (
    <SafeFrame class="pointer-events-none pixelated">
      <View class="absolute inset-0">
        <Plate part="vitals" width={120 * px()} class="absolute top-0 start-2">
          <Opening name="portrait"><Image hidden src="base/ui/skin/portrait" class="size-full object-cover" /></Opening>
          <Opening name="hearts" class="place-items-center">
            <IconMeter icon="base/ui/skin/heart" size={11 * px()} label={t("cavern.health")} value={health()?.value ?? 0} max={health()?.max ?? 0} />
          </Opening>
          <Opening name="dash">
            <Progress label={dashReady() ? t("cavern.dash.ready") : t("cavern.dash.cooling")} segments={8} value={charge()} max={1} part={dashReady() ? "dash" : "dash-spent"} />
          </Opening>
        </Plate>

        <Plate part="embers" width={64 * px()} class="absolute top-0 end-2" cue="pop" cueKey={embers()?.taken ?? 0} label={t("cavern.shards")}>
          <Opening name="shard" class="place-items-center"><Image hidden src="base/ui/icon-shard" class="size-full object-contain" /></Opening>
          <Opening name="count" class="place-items-center">
            <Text part="ember-count">{`${embers()?.taken ?? 0}/${embers()?.total ?? 0}`}</Text>
          </Opening>
        </Plate>

        <Show when={guardian()?.state === STATE.idle || guardian()?.state === STATE.slam}>
          <BossBar
            part="guardian"
            class={`absolute self-center ${narrow() ? "top-28" : viewport().width < 900 ? "top-0 translate-x-9" : "top-0"}`}
            width={156 * px()}
            name={t("cavern.guardian")}
            phase={guardian()?.state === STATE.slam ? t("cavern.slam") : t("cavern.idle")}
            value={boss()?.value ?? 0}
            max={boss()?.max}
            segments={boss()?.max}
            trail
            healthPart="lava"
          />
        </Show>

        <Show when={!touch() && (focus()?.focus ?? 0) !== 0}>
          <View part="sign" class="absolute bottom-16 self-center flex-row items-center">
            <InputGlyph action="use" size="sm" part="cap" />
            <Text part="sign-word">{t("cavern.hint.lever")}</Text>
          </View>
        </Show>
      </View>

      {/* Keep the three moves in place when the lever comes into reach. */}
      <Show when={touch()}>
        <TouchPause class={`absolute end-2 top-16 size-[${28 * px()}px]`} label={t("shell.pause")} />
        <Show when={(focus()?.focus ?? 0) !== 0}>
          <VirtualJoystick id="touch-use" action="use" kind="button" label={t("cavern.hint.lever")}
            class={`size-[${46 * px()}px] absolute self-center ${narrow() ? "bottom-72" : viewport().width < 800 ? "bottom-44" : "bottom-16"}`} part="lever">
            <Image hidden src="base/ui/skin/act-use" class="object-contain" style={{ width: `${20 * px()}px`, height: `${20 * px()}px` }} />
          </VirtualJoystick>
        </Show>
        <View class="absolute bottom-4 start-6 pointer-events-auto">
          <VirtualJoystick id="stick" action="move" floating label={t("cavern.hint.run")} class={`size-[${60 * px()}px]`} />
        </View>
        <View class={`absolute end-4 flex-row gap-x-2 pointer-events-auto ${narrow() ? "bottom-40" : "bottom-6"}`}>
          {button("touch-slash", "attack", "act-slash")}
          {button("touch-dash", "dash", "act-dash")}
          {button("touch-jump", "jump", "act-jump")}
        </View>
      </Show>
    </SafeFrame>
  );
}
