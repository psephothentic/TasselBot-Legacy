/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
/* TasselBot adapter: keep the approved Grok-derived palette while satisfying Rakazo's renderer. */
export const botEyeColor = "#171717";
export const lightTokens = {
  background: "#fcfcfc",
  foreground: "#171717",
};
export const tokens = {
  background: "var(--surface-canvas)",
  foreground: "var(--foreground-primary)",
};

export type ResolvedAppearance = "light" | "dark";
export type ColorTokens = {
  card: string;
  foreground: string;
  mutedForeground: string;
  accent: string;
  secondary: string;
  muted: string;
  destructiveFill: string;
  destructiveForeground: string;
  [key: string]: string;
};
export type WebColorTokens = ColorTokens;

export const pageIconBars = ["#489D61", "#E7712E", "#BC3B3D", "#3E82F3"] as const;

export function cssVariableName(token: string): string {
  return `--${token.replace(/[A-Z]/g, (letter) => `-${letter.toLowerCase()}`)}`;
}

// Chat diagrams use the same approved TasselBot neutral surfaces as the native shell.
export function webTokensForAppearance(appearance: ResolvedAppearance): WebColorTokens {
  const dark = appearance === "dark";
  return {
    background: dark ? "#070707" : "#fcfcfc",
    dialog: dark ? "#171717" : "#ffffff",
    foreground: dark ? "#f3f3f3" : "#171717",
    card: dark ? "#202020" : "#f0f0ef",
    secondary: dark ? "#303030" : "#e9e9e8",
    muted: dark ? "#222222" : "#f4f4f3",
    mutedForeground: dark ? "#a8a8a8" : "#6d6d6d",
    accent: dark ? "#343434" : "#e5e5e4",
    destructiveFill: "#c74646",
    destructiveForeground: "#ffffff",
  };
}
