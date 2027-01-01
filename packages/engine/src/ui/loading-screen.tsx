// The loading screen of a game that mounts none: its picture, its name and one
// thin line, in its own color and face. It is laid out as the page and the
// window lay out the moment before it (shell.css `#og-boot`, og-render
// gpu/opening.rs), so the change from one to the other is not seen.
import { Image, Show, Text, View, t } from "@origingame/engine/ui";
// By its name: a native bundle shares the engine's modules, and a path would bring a second copy.
import { type LoadingLook, type LoadingView, setDefaultLoading } from "@origingame/engine/ui/loading";
import "./loading.en.strings.ts";

function LoadingScreen(props: { view: LoadingView; look: LoadingLook }) {
  const { view, look } = props;
  // Dark words on a light ground, light ones on a dark.
  const ink = look.light ? "text-black" : "text-white";
  const line = look.light ? "bg-black" : "bg-white";
  return (
    <View class="absolute inset-0 flex-col justify-end">
      <Show when={look.image}><Image src={look.image} class="absolute inset-0 w-full h-full object-cover" /></Show>
      <View class="flex-col gap-4 pl-safe-12 pr-safe-12 pb-safe-12 phone:pl-safe-6 phone:pr-safe-6 phone:pb-safe-10 short:pl-safe-8 short:pr-safe-8 short:pb-safe-6">
        <Text class={`text-3xl short:text-2xl phone:text-2xl ${ink}`}>{look.name}</Text>
        <Show
          when={!view.error}
          fallback={
            <View class="flex-row items-center gap-6" onPress={() => view.retry()}>
              <Text class={`text-sm ${ink}`}>{t("loading.failed")}</Text>
              <Text class={`text-sm underline ${ink}`}>{t("loading.retry")}</Text>
            </View>
          }
        >
          <View class="h-6 flex-col justify-center">
            <Show when={!view.waiting} fallback={<Text class={`text-sm ${ink}`}>{t("loading.press")}</Text>}>
              <View class="w-64 h-0.5">
                <View class={`absolute inset-0 opacity-25 ${line}`} />
                <View class={`absolute left-0 top-0 bottom-0 ${line}`} style={{ width: `${view.progress * 100}%` }} />
              </View>
            </Show>
          </View>
        </Show>
      </View>
    </View>
  );
}

setDefaultLoading((view, look) => <LoadingScreen view={view} look={look} />);
