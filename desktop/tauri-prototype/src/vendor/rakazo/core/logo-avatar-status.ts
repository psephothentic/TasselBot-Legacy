/* Vendored from Rakazo at bc27b42d7e90795f964dedb69f84bbfe762c6af0; see vendor/rakazo/UPSTREAM.md for Apache-2.0 licensing and local adaptations. */
/* TasselBot compatibility adapter copied from Rakazo's pinned logo-avatar-activity-store.ts. */
import { isRunWaitingOnUser, isRunWorking } from "./runs/run-state";
import type { LogoAvatarActivity } from "./avatars/logo-avatar-activity";

/** Preserve Rakazo's conservative status fallback; no reading or typing is inferred from text. */
export function logoAvatarStatusActivity(status?: string): LogoAvatarActivity {
  if (status === "failed") return "error";
  if (status && isRunWaitingOnUser(status)) return "waiting";
  return status && isRunWorking(status) ? "working" : "idle";
}
