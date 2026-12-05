import { Text, View, packClass } from "@origingame/engine/ui";

export interface RibbonProps {
  /** Caller classes, applied last to the root (a placement in the card's corner). */
  class?: string;
  /** The ribbon's words (NEW, SALE); also what a screen reader announces. */
  text: string;
  /** Where it sits: topRight (empty or any other word), topLeft, bottomRight, bottomLeft or center (a stamp, with the stamp entrance instead of the corner one). */
  corner: string;
  /** Its tone: primary (empty), success, warn, danger or info; any other word sets no tone. */
  tone: string;
}

/**
 * A short tag such as NEW, SALE or −50% across a corner of a card or offer,
 * or stamped across its middle (SOLD OUT), from `text`, `corner` and `tone`.
 * A strip across a corner of whatever it lies over (or a stamp across
 * its middle). Its box only holds and cuts the strip: it draws nothing
 * of its own, so the card under it shows. A game puts the box in the
 * corner it names of a positioned card that clips (`overflow: hidden`),
 * and the card's own corner cuts the strip's ends.
 *
 * Also known as: corner ribbon, sash, banner tag, sale tag, new badge, stamp, corner banner.
 */
export function Ribbon(props: RibbonProps) {
  return (
    <View class={`@Layout.content relative group/corner ${packClass("Ribbon", "root")} w-3xl h-xxl pointer-events-none p-0 overflow-hidden ${props.class ?? ""}`} data-top-left={props.corner === 'topLeft'} data-bottom-right={props.corner === 'bottomRight'} data-bottom-left={props.corner === 'bottomLeft'} data-center={props.corner === 'center'}>
      <View class={`${packClass("Ribbon", "strip")} absolute top-lg left-section w-3xl items-center rotate-45 py-0.5 px-0 gap-0 group-data-bottom-right/corner:top-3xl group-data-bottom-right/corner:-rotate-45 group-data-bottom-left/corner:top-3xl group-data-bottom-left/corner:-left-section group-data-bottom-left/corner:rotate-45 group-data-center/corner:top-xxl group-data-center/corner:left-lg group-data-center/corner:w-xxl group-data-center/corner:-rotate-8 group-data-top-left/corner:-left-section group-data-top-left/corner:-rotate-45`} role="status" label={props.text} data-play-stamp={(props.corner === 'center' ? 'stamp' : 'enter') === "stamp"} data-play-enter={(props.corner === 'center' ? 'stamp' : 'enter') === "enter"} data-tone-primary={(props.tone || 'primary') === "primary"} data-tone-success={props.tone === "success"} data-tone-warn={props.tone === "warn"} data-tone-danger={props.tone === "danger"} data-tone-info={props.tone === "info"}>
        <Text class={`max-w-xl whitespace-nowrap text-ellipsis`}>{props.text}</Text>
      </View>
    </View>
  );
}

export const fixtures: Record<string, Partial<RibbonProps>> = {
  default: {"text":"New","corner":"","tone":"danger"},
  topLeft: {"text":"Sale","corner":"topLeft","tone":"success"},
  bottomRight: {"text":"−50%","corner":"bottomRight","tone":"warn"},
  bottomLeft: {"text":"Rank 1","corner":"bottomLeft","tone":"info"},
  stamp: {"text":"Sold out","corner":"center","tone":"primary"},
  overflow: {"text":"Limited edition of the Ninefold Gate","corner":"","tone":"danger"},
};
