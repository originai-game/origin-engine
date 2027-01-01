// The page's dynamic range as the engine Worker hears it (`dynamic-range`),
// and the page's own canvas that lets the Worker's show it.
//
// Chrome on Windows shows nothing over SDR white of a canvas drawn in a
// Worker, though its `extended` tone mapping is accepted and reads back: what
// lies above is cut flat, which has less detail than standard range. The same
// drawing on a canvas of the page is shown in full, and so is the Worker's
// while anything else on the page is HDR. So the page lays a clear `extended`
// canvas over itself while the game's is `extended`. It is drawn on once.
//
// Seen on Chrome 159.0.8154.113, Windows, RTX 5060. No Chromium issue names it
// (searched January 2027); https://crbug.com/567321057, fixed since 156, was the
// same on macOS for the page's own canvas. To tell whether this can go: on a
// Windows HDR display, draw 2 and 3 times SDR white in a Worker's `extended`
// canvas with nothing else on the page, and capture the window in float (a
// readback of the canvas does not show the fault). Once 3 is brighter than 2
// there, send the page's range as it is.
//
// A clear PQ picture in the canvas's place works too, but the first time it is
// drawn Chrome compiles for it on the GPU process's main thread: 1.2 s in the
// loading screen and 2.2 s as it lifts.

/** What of WebGPU the canvas takes. */
interface Gpu {
  requestAdapter(): Promise<{ requestDevice(): Promise<Device> } | null>;
}
interface Device {
  readonly lost: Promise<unknown>;
  readonly queue: { submit(buffers: readonly unknown[]): void };
  createCommandEncoder(): { beginRenderPass(pass: object): { end(): void }; finish(): unknown };
  destroy(): void;
}
interface Context {
  configure(configuration: object): void;
  getConfiguration?(): { toneMapping?: { mode?: string } } | null;
  getCurrentTexture(): { createView(): unknown };
}

/** Lays the clear canvas over `document`; false, with nothing left behind, where the browser shows no such canvas. */
function lay(canvas: HTMLCanvasElement, device: Device, document: Document): boolean {
  const context = canvas.getContext("webgpu") as Context | null;
  try {
    context?.configure({ device, format: "rgba16float", colorSpace: "display-p3", alphaMode: "premultiplied", toneMapping: { mode: "extended" } });
  } catch {
    return false;
  }
  if (context?.getConfiguration?.()?.toneMapping?.mode !== "extended") return false;
  canvas.width = canvas.height = 1;
  canvas.setAttribute("aria-hidden", "true");
  // Over the whole page: at any zoom, whatever part of the game shows has some of it.
  Object.assign(canvas.style, { position: "fixed", inset: "0", width: "100%", height: "100%", zIndex: "2147483647", pointerEvents: "none" });
  document.body.append(canvas);
  const encoder = device.createCommandEncoder();
  encoder.beginRenderPass({ colorAttachments: [{ view: context.getCurrentTexture().createView(), loadOp: "clear", storeOp: "store", clearValue: [0, 0, 0, 0] }] }).end();
  device.queue.submit([encoder.finish()]);
  return true;
}

/**
 * Tells `worker` each change of the page's `(dynamic-range: high)`: high only
 * once the clear canvas is up, so a page that cannot have it keeps standard
 * range. The canvas goes when the display turns to standard range, when the
 * Worker says its own stayed at it (`range-standard`), when its device is lost
 * (standard range then stays until the display changes) and with the returned stop.
 */
export function followRange(worker: Worker, document: Document | undefined): () => void {
  // Chrome says `high` of an HDR display only some 0.1 s after the page began, and the window may move to another.
  const range = globalThis.matchMedia?.("(dynamic-range: high)");
  if (!range || !document) return () => {};
  const tell = (high: boolean) => worker.postMessage({ type: "dynamic-range", high });
  let drop = () => {};
  const changed = async () => {
    drop();
    if (!range.matches) return tell(false);
    const canvas = document.createElement("canvas");
    let device: Device | undefined;
    let dropped = false;
    drop = () => {
      if (dropped) return;
      dropped = true;
      canvas.remove();
      device?.destroy();
    };
    try {
      device = await (await (globalThis.navigator as { gpu?: Gpu } | undefined)?.gpu?.requestAdapter())?.requestDevice();
    } catch {
      return;
    }
    if (!device) return;
    // The range changed, or the shell stopped, meanwhile.
    if (dropped) return device.destroy();
    if (!lay(canvas, device, document)) return drop();
    void device.lost.then(() => {
      if (dropped) return;
      drop();
      tell(false);
    });
    tell(true);
  };
  const standard = (e: MessageEvent) => {
    if ((e.data as { type: string }).type === "range-standard") drop();
  };
  range.addEventListener?.("change", changed);
  worker.addEventListener("message", standard);
  if (range.matches) void changed();
  return () => {
    range.removeEventListener?.("change", changed);
    worker.removeEventListener("message", standard);
    drop();
  };
}
