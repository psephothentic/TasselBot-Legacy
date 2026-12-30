import type { AvatarShape } from "../../runtime/contracts";

/** Stable persisted avatar shapes mapped to Old Tassel's original silhouette set. */
export const TASSEL_SHAPE_FOR_AVATAR: Readonly<Record<AvatarShape, string>> = {
  orb: "halo",
  drop: "leaf",
  cloud: "wisp",
  twin: "bloom",
  capsule: "quill",
  triangle: "solstice",
  square: "beacon",
};
