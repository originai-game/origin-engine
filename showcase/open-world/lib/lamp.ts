// A 40 cd lantern gives about 2 lx on the road four metres below it.
// PointLight and emissiveIntensity share the frame's 28 571 cd and cd/m² scale.
export const LAMP_INTENSITY = 40 / 28_571;
// Seen side-on, the lantern presents its mean diameter times its height.
export const LAMP_LUMINANCE = LAMP_INTENSITY / ((0.18 + 0.13) * 0.36);
