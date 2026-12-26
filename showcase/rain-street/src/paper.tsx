// The inspector's papers, which everything the game says is written on: a sheet
// of a given size that gives way to a smaller screen, and what he pins or
// clips to it.
import { Image, Text, View, t, useViewport, type UiChild } from "@origingame/engine/ui";

/** A phone's screen, either way up. */
export function useSmall(): () => boolean {
  const viewport = useViewport();
  return () => viewport().width < 900 || viewport().height < 550;
}

/** One paper, as large as asked or as the screen allows. */
export function Paper(props: { part: "sheet" | "form" | "spread" | "slip"; width: number; height: number; class?: string; children?: UiChild }): UiChild {
  const viewport = useViewport();
  return (
    <View part={props.part} class={`flex-none ${props.class ?? ""}`} style={{ width: `${Math.min(props.width, viewport().width - 16)}px`, height: `${Math.min(props.height, viewport().height - 16)}px` }}>
      {props.children}
    </View>
  );
}

export function Heading(props: { children: string }): UiChild {
  return <Text role="heading" level={1} part="heading" class="flex-none text-5xl short:text-3xl phone:text-3xl">{props.children}</Text>;
}

/** A suspect's photograph under its clip, `width` across. */
export function Photo(props: { who: string; width: number }): UiChild {
  return (
    <View class="relative flex-none" style={{ width: `${props.width}px`, height: `${(props.width * 328) / 300}px` }}>
      <Image part="photo" src={FACES[props.who]!} class="absolute inset-0 size-full" />
      <Image hidden src="base/ui/clip" class="absolute -top-3 start-4 w-3 h-11" />
    </View>
  );
}

const FACES: Record<string, string> = { mei: "base/ui/face-mei", song: "base/ui/face-song", gao: "base/ui/face-gao" };

/** The name of the game in neon: its own sign in Chinese, plain tubes in another language. */
export function Neon(): UiChild {
  return () => t("title.sign") === ""
    ? <Image label={t("title.name")} src="base/ui/neon" class="w-96 h-26 short:w-64 short:h-17 phone:w-64 phone:h-17" />
    : <Text role="heading" level={1} part="neon" class="text-6xl short:text-4xl phone:text-4xl">{t("title.sign")}</Text>;
}
