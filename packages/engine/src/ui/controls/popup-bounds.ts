import { useViewport, type HostProps, type SlotPiece } from "@origingame/engine/ui";

export interface PopupBoundsOptions {
  /** Extra margin inside the 4-sided safe/HUD area: scalar px or `[top, right, bottom, left]` (default `8`). */
  margin?: number | readonly [number, number, number, number] | undefined;
  /** Which viewport inset band to clamp within (default `"safe"`). */
  safeArea?: "safe" | "hud" | "none" | undefined;
}

/**
 * 4-sided device safe-area bounds shared by anchored popups. Uses asymmetric
 * per-side insets (`safeArea.top / right / bottom / left`) + native Rust
 * `anchorSafeArea` & `anchorConstrainSize`, eliminating worst-edge symmetric
 * margin waste on notched phones while keeping every popup inside the screen.
 */
export function popupBounds(options?: PopupBoundsOptions): SlotPiece<object, unknown, unknown> {
  const viewport = useViewport();
  return {
    host: () => {
      const v = viewport();
      const m = options?.margin ?? 8;
      const [mt, mr, mb, ml] = typeof m === "number" ? [m, m, m, m] : m;
      const safe = options?.safeArea ?? "safe";
      const insetTop = safe === "none" ? 0 : v.safeArea.top;
      const insetRight = safe === "none" ? 0 : v.safeArea.right;
      const insetBottom = safe === "none" ? 0 : v.safeArea.bottom;
      const insetLeft = safe === "none" ? 0 : v.safeArea.left;
      const maxW = Math.max(0, v.width - insetLeft - insetRight - ml - mr);
      const maxH = Math.max(0, v.height - insetTop - insetBottom - mt - mb);
      return {
        clamp: "edge",
        clampMargin: `${mt} ${mr} ${mb} ${ml}`,
        anchorSafeArea: safe,
        anchorConstrainSize: true,
        style: {
          minWidth: 0,
          maxWidth: `${maxW}px`,
          maxHeight: `${maxH}px`,
        },
      } as unknown as Partial<HostProps>;
    },
  };
}
