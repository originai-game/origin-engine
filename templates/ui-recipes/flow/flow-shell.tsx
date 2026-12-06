// On-demand interactive-film / VN flow shell recipe (chapters, flowchart, gallery).
// Install into a project via `og add ui FlowShell` (never bundled into non-VN scaffolds).
import { og, type Texture, type World } from "@origingame/engine";
import { Show, View, t, useStore, type UiChild } from "@origingame/engine/ui";
import { FlowChaptersPanel, FlowChartPanel, FlowGalleryPanel } from "@origingame/engine/ui/game";

export interface FlowShellProps {
  readonly world: World;
  readonly view: () => string;
  readonly onBack: () => void;
  readonly onPlay: () => void;
}

export function FlowShellRoutes(props: FlowShellProps): UiChild {
  const scope = og.ui.scope(props.world, "flow-shell");
  const nav = useStore(scope.writable("nav", { selectedNode: "", selectedChapter: "", selectedEnding: "", zoom: 1, panX: 0, panY: 0 }));
  const flow = () => og.flow.current(props.world);
  const fv = () => { const f = flow(); return f !== null ? og.flow.view(props.world, f) : null; };
  const chart = () => {
    const d = fv()?.dialogue ?? "";
    if (!d) return null;
    const res = og.flow.chart(props.world, d);
    return res.ok ? res.value : null;
  };
  const layer = (name: string) => (props.view() === name ? "absolute inset-0" : "hidden");
  const jump = (node: string) => {
    const f = flow();
    if (f !== null && node) {
      const res = og.flow.jump(props.world, f, { node, vars: null });
      if (res.ok) props.onPlay();
    }
  };
  const nodes = () => (chart()?.nodes ?? []).map((n) => ({
    id: n.node, x: n.x, y: n.y, label: n.title,
    icon: n.ending ? "crown" : n.chapter ? "flag" : "play",
    state: n.node === fv()?.node ? "current" : "done",
    shape: n.ending ? "diamond" : n.chapter ? "square" : "circle",
    team: "",
  }));
  const links = () => (chart()?.links ?? []).map((l, i) => ({ id: `${l.from}->${l.to}:${i}`, points: l.points, active: true }));
  const viewBox = (): readonly [number, number, number, number] => {
    const c = chart();
    return c ? [0, 0, c.width, c.height] : [0, 0, 720, 360];
  };
  return (
    <>
      <Show when={props.view() === "flowchart"}>
        <View class={layer("flowchart")} modal focusGroup="stop" focusMemory>
          <FlowChartPanel id="flow-chart" nodes={nodes()} links={links()} view={viewBox()}
            zoom={nav().zoom} panX={nav().panX} panY={nav().panY}
            selected={nav().selectedNode || fv()?.node || ""} detail={fv()?.node ?? ""} canPlay={Boolean(nav().selectedNode || fv()?.node)}
            onViewportChange={(_, vp) => { scope.writable("nav", nav()).set({ ...nav(), panX: vp.x, panY: vp.y, zoom: vp.zoom }); }}
            onPick={(_, id) => { scope.writable("nav", nav()).set({ ...nav(), selectedNode: id }); }}
            onPlay={() => jump(nav().selectedNode || fv()?.node || "")}
            onBack={props.onBack} />
        </View>
      </Show>
      <Show when={props.view() === "chapters"}>
        <View class={layer("chapters")} modal focusGroup="stop" focusMemory>
          <FlowChaptersPanel
            chapters={(chart()?.nodes ?? []).filter((n) => n.chapter !== "").map((n) => ({ id: n.node, title: t(n.chapter), thumb: n.poster as Texture | 0, locked: false }))}
            selected={nav().selectedChapter}
            onSelect={(_, key) => { if (key) jump(key); }}
            onBack={props.onBack} />
        </View>
      </Show>
      <Show when={props.view() === "gallery"}>
        <View class={layer("gallery")} modal focusGroup="stop" focusMemory>
          <FlowGalleryPanel
            endings={(chart()?.nodes ?? []).filter((n) => n.ending !== "").map((n) => ({ id: n.node, title: t(n.ending), thumb: n.poster as Texture | 0, locked: false }))}
            selected={nav().selectedEnding}
            onSelect={(_, key) => { if (key) jump(key); }}
            onBack={props.onBack} />
        </View>
      </Show>
    </>
  );
}
