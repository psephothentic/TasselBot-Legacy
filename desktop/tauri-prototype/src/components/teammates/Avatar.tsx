import { memo } from "react";
import type { TeammateRecord } from "../../runtime/contracts";
import { avatarPresentation, teammateActivity } from "../../runtime/contracts";
import { TasselAvatar } from "../../vendor/old-tassel/ui-web/tassel-avatar";
import type { TasselAvatarState } from "../../vendor/old-tassel/core/avatars/tassel-avatar";
import { TASSEL_SHAPE_FOR_AVATAR } from "./avatarAdapter";

export type AvatarActivity = TasselAvatarState;
type AvatarSize = "small" | "regular" | "large";

const sizes: Readonly<Record<AvatarSize, number>> = { small: 24, regular: 36, large: 76 };

/** Runtime-validated avatar identities rendered through Old Tassel's original animated component. */
export const Avatar = memo(function Avatar({
  teammate,
  size = "regular",
  activity,
  previewAvatar,
  activitySource = "runtime",
}: {
  teammate: TeammateRecord;
  size?: AvatarSize;
  activity?: AvatarActivity;
  previewAvatar?: { shape: ReturnType<typeof avatarPresentation>["shape"]; color: string; tone?: string };
  activitySource?: "runtime" | "preview";
}) {
  const currentActivity = activity ?? teammateActivity(teammate);
  const presentation = previewAvatar ?? avatarPresentation(teammate.profile.avatar);

  return (
    <span
      className={`avatar avatar-${size}`}
      data-avatar-color={presentation.tone ?? avatarPresentation(teammate.profile.avatar).tone}
      data-avatar-shape={presentation.shape}
      data-avatar-state={currentActivity}
      data-activity-source={activitySource}
      aria-hidden="true"
    >
      <TasselAvatar
        shapeId={TASSEL_SHAPE_FOR_AVATAR[presentation.shape]}
        color={presentation.color}
        size={sizes[size]}
        state={currentActivity}
        interactive={size === "large"}
        motion
        className="avatar-tassel"
      />
    </span>
  );
});
