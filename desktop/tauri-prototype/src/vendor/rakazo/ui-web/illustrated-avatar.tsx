/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
/* Modified for TasselBot: local Vite resolution and compatibility changes are documented in UPSTREAM.md. */
import { illustratedAvatar } from "@rakazo/core/illustrated-avatar";
import type { BotAvatarProps } from "./bot-avatar";

export default function IllustratedAvatar({
  avatarSet,
  color,
  identity = "",
  size = 36,
  animate,
}: BotAvatarProps & { animate: boolean }) {
  const svg = illustratedAvatar(avatarSet, color, identity, animate);
  return svg ? (
    <img alt="" width={size} height={size} src={`data:image/svg+xml,${encodeURIComponent(svg)}`} />
  ) : null;
}
