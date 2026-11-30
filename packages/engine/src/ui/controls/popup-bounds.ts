import { useViewport, type SlotPiece } from "@origingame/engine/ui";

/**
 * Device geometry shared by anchored controls. The host anchor clamps with
 * one symmetric margin, so use the largest unsafe edge on both axes. These
 * are surface coordinates, not theme measures: packs still own popup width,
 * padding and preferred height, within this hard device bound.
 */
export function popupBounds(): SlotPiece<object, unknown, unknown> {
  const viewport = useViewport();
  return {
    host: () => {
      const v = viewport();
      const margin = Math.max(0, v.safeArea.left, v.safeArea.right, v.safeArea.top, v.safeArea.bottom);
      return {
        clamp: "edge",
        clampMargin: margin,
        style: {
          minWidth: 0,
          maxWidth: `${Math.max(0, v.width - margin * 2)}px`,
          maxHeight: `${Math.max(0, v.height - margin * 2)}px`,
        },
      };
    },
  };
}
