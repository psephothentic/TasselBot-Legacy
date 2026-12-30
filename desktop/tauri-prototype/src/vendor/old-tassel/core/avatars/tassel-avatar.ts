/* Source: Old Tassel packages/core/src/avatars/tassel-avatar.ts, Apache-2.0. See ../UPSTREAM.md. */
import { lightTokens } from "../../../rakazo/ui-tokens";
import { isRunWaitingOnUser, isRunWorking } from "../../../rakazo/core/runs/run-state";
import { botEyeInk } from "../../../rakazo/core/avatars/bot-avatar-colors";
import type { LogoAvatarActivity } from "../../../rakazo/core/avatars/logo-avatar-activity";

export interface TasselShapeDef {
  id: string;
  label: string;
  /** SVG path in a normalized 0..100 coordinate space. */
  path: string;
  /** Optical center (cx, cy) for the two-eye face within 0..100 space. */
  eyeCenter: { x: number; y: number };
}

export interface NightshiftColorDef {
  id: string;
  name: string;
  hex: string;
}

export type TasselAvatarState =
  | "idle"
  | "thinking"
  | "working"
  | "speaking"
  | "waiting"
  | "offline";

export const TASSEL_AVATAR_STATES: readonly { id: TasselAvatarState; label: string }[] = [
  { id: "idle", label: "Idle" },
  { id: "thinking", label: "Thinking" },
  { id: "working", label: "Working" },
  { id: "speaking", label: "Speaking" },
  { id: "waiting", label: "Waiting" },
  { id: "offline", label: "Offline" },
];

export const TASSEL_SHAPE_VIEWBOX = "-8 -8 116 116";

/** Thirteen approved Tassel/Nightshift silhouettes in a shared 0..100 geometric box. */
export const TASSEL_SHAPES: readonly TasselShapeDef[] = [
  {
    id: "halo",
    label: "Halo",
    path: "M 50 13 A 37 37 0 1 0 50 87 A 37 37 0 1 0 50 13 Z",
    eyeCenter: { x: 50, y: 50 },
  },
  {
    id: "bloom",
    label: "Bloom",
    path: "M 36.12 21.17 C 38.56 5.45, 61.44 5.45, 63.88 21.17 C 77.7 13.28, 91.97 31.16, 81.2 42.88 C 95.98 48.76, 90.89 71.07, 75.02 69.95 C 79.64 85.18, 59.02 95.11, 50 82 C 40.98 95.11, 20.36 85.18, 24.98 69.95 C 9.11 71.07, 4.02 48.76, 18.8 42.88 C 8.03 31.16, 22.3 13.28, 36.12 21.17 Z",
    eyeCenter: { x: 50, y: 50 },
  },
  {
    id: "solstice",
    label: "Solstice",
    path: "M 50 10 C 58 10, 60 24, 68 32 C 76 40, 90 42, 90 50 C 90 58, 76 60, 68 68 C 60 76, 58 90, 50 90 C 42 90, 40 76, 32 68 C 24 60, 10 58, 10 50 C 10 42, 24 40, 32 32 C 40 24, 42 10, 50 10 Z",
    eyeCenter: { x: 50, y: 50 },
  },
  {
    id: "leaf",
    label: "Leaf",
    path: "M 85 15 C 87 44, 74 75, 45 85 C 31 90, 20 88, 15 84 C 12 79, 11 68, 16 54 C 26 26, 57 13, 85 15 Z",
    eyeCenter: { x: 49, y: 51 },
  },
  {
    id: "aether",
    label: "Aether",
    path: "M 50 10 C 57 10, 86 37, 86 58 C 86 78, 70 90, 50 90 C 30 90, 14 78, 14 58 C 14 37, 43 10, 50 10 Z",
    eyeCenter: { x: 50, y: 55 },
  },
  {
    id: "crescent",
    label: "Crescent",
    path: "M 56 12 C 60 11, 62 16, 57 22 C 47 34, 38 44, 21 51 C 14 54, 12 60, 16 67 C 24 81, 41 88, 59 86 C 78 84, 90 67, 89 47 C 88 27, 73 13, 56 12 Z",
    eyeCenter: { x: 58, y: 54 },
  },
  {
    id: "vessel",
    label: "Vessel",
    path: "M 50 31 C 43 17, 22 15, 15 31 C 9 45, 18 62, 43 82 C 47 86, 53 86, 57 82 C 82 62, 91 45, 85 31 C 78 15, 57 17, 50 31 Z",
    eyeCenter: { x: 50, y: 49 },
  },
  {
    id: "flux",
    label: "Flux",
    path: "M 24 15 C 36 22, 64 22, 76 15 C 83 12, 88 17, 85 24 C 78 36, 78 64, 85 76 C 88 83, 83 88, 76 85 C 64 78, 36 78, 24 85 C 17 88, 12 83, 15 76 C 22 64, 22 36, 15 24 C 12 17, 17 12, 24 15 Z",
    eyeCenter: { x: 50, y: 50 },
  },
  {
    id: "orbital",
    label: "Orbital",
    path: "M 42 19 C 56 15, 70 21, 77 31 C 85 28, 94 29, 96 35 C 98 41, 90 49, 81 55 C 79 70, 67 80, 52 82 C 39 84, 27 77, 21 68 C 13 70, 6 69, 4 63 C 2 57, 10 49, 19 43 C 22 30, 30 22, 42 19 Z",
    eyeCenter: { x: 50, y: 51 },
  },
  {
    id: "sprout",
    label: "Sprout",
    path: "M 50 34 C 42 20, 23 16, 17 29 C 12 41, 18 87, 50 87 C 82 87, 88 41, 83 29 C 77 16, 58 20, 50 34 Z",
    eyeCenter: { x: 50, y: 54 },
  },
  {
    id: "beacon",
    label: "Beacon",
    path: "M 50 13 C 68 13, 79 27, 82 48 L 85 72 C 86 81, 79 87, 71 84 C 66 82, 64 79, 60 83 C 54 89, 46 89, 40 83 C 36 79, 34 82, 29 84 C 21 87, 14 81, 15 72 L 18 48 C 21 27, 32 13, 50 13 Z",
    eyeCenter: { x: 50, y: 49 },
  },
  {
    id: "wisp",
    label: "Wisp",
    path: "M 67 12 C 70 11, 72 15, 70 21 C 68 30, 74 37, 80 46 C 89 60, 81 87, 51 87 C 27 87, 14 70, 17 48 C 20 31, 36 25, 49 20 C 57 17, 63 13, 67 12 Z",
    eyeCenter: { x: 49, y: 56 },
  },
  {
    id: "quill",
    label: "Quill",
    path: "M 85 13 C 90 16, 87 31, 75 41 C 81 44, 81 52, 70 59 C 75 63, 73 71, 61 75 C 51 87, 32 91, 20 85 C 11 80, 12 64, 19 46 C 30 22, 60 11, 85 13 Z",
    eyeCenter: { x: 44, y: 53 },
  },
];

/** Calm Nightshift pastel palette arranged as two 7-column swatch rows. */
export const NIGHTSHIFT_COLORS: readonly NightshiftColorDef[] = [
  { id: "mint", name: "Tassel Mint", hex: "#A7D7CC" },
  { id: "sage", name: "Botanical Sage", hex: "#9BC4B4" },
  { id: "eucalyptus", name: "Deep Eucalyptus", hex: "#78A49B" },
  { id: "sky", name: "Powder Sky", hex: "#B6D3EE" },
  { id: "periwinkle", name: "Periwinkle Mist", hex: "#98A7CC" },
  { id: "lavender", name: "Soft Lavender", hex: "#B7A6D8" },
  { id: "plum", name: "Muted Plum", hex: "#8B72A6" },
  { id: "blush", name: "Blush Pink", hex: "#F0B9D1" },
  { id: "berry", name: "Dusky Berry", hex: "#C66A7F" },
  { id: "terracotta", name: "Soft Terracotta", hex: "#E89C82" },
  { id: "butter", name: "Butter Cream", hex: "#F3DE9D" },
  { id: "moss", name: "Meadow Moss", hex: "#A8D08D" },
  { id: "stone", name: "Warm Stone", hex: "#C8BDB3" },
  { id: "slate", name: "Nightshift Slate", hex: "#8C9AA6" },
];

export const NIGHTSHIFT_COLOR_HEXES: readonly string[] = NIGHTSHIFT_COLORS.map(
  (swatch) => swatch.hex,
);

export function resolveTasselShape(shapeId: string): TasselShapeDef {
  return TASSEL_SHAPES.find((shape) => shape.id === shapeId) ?? TASSEL_SHAPES[0]!;
}

export function resolveTasselShapeByIndex(shapeIndex: number): TasselShapeDef {
  const count = TASSEL_SHAPES.length;
  const normalized = Number.isFinite(shapeIndex)
    ? ((Math.trunc(shapeIndex) % count) + count) % count
    : 0;
  return TASSEL_SHAPES[normalized] ?? TASSEL_SHAPES[0]!;
}

export function tasselShapeIndex(shapeId: string): number {
  const idx = TASSEL_SHAPES.findIndex((shape) => shape.id === shapeId);
  return idx >= 0 ? idx : 0;
}

/** Maps real runtime run/call state to one of the six Tassel avatar animations. */
export function resolveTasselAvatarState({
  status,
  activity,
}: {
  status?: string | null;
  activity?: LogoAvatarActivity;
}): TasselAvatarState {
  if (status === "speaking") return "speaking";
  if (activity === "reading" || activity === "writing" || status === "thinking") return "thinking";
  if (activity === "computer" || activity === "working" || isRunWorking(status)) return "working";
  if (activity === "waiting" || isRunWaitingOnUser(status) || status === "waiting") {
    return "waiting";
  }
  if (status === "offline" || status === "paused") return "offline";
  return "idle";
}

/** High-contrast eye ink for Tassel pastel silhouettes across light/dark surfaces. */
export function tasselEyeInk(bodyHex: string): string {
  return botEyeInk(bodyHex, lightTokens);
}
