import { memo, useLayoutEffect, useRef, useState } from "react";
import type { AnimationEvent as ReactAnimationEvent, Ref } from "react";
import { avatarPresentation } from "../../runtime/contracts";
import type { AvatarShape, TeammateRecord } from "../../runtime/contracts";
import { useMotionVisibility } from "../../hooks/useMotionVisibility";

export type AvatarActivity = "idle" | "thinking" | "working" | "speaking" | "waiting" | "complete" | "offline";
type AvatarSize = "small" | "regular" | "large";

const avatarShapePath: Readonly<Record<AvatarShape, string>> = {
  orb: "M33 4C48 4 58 15 57 31C56 47 45 58 30 58C15 58 5 47 5 32C5 16 17 4 33 4Z",
  drop: "M32 4C38 13 53 28 53 39C53 51 44 59 32 59C20 59 11 51 11 39C11 28 26 13 32 4Z",
  cloud: "M17 48C9 48 5 43 5 36C5 29 10 24 17 23C19 13 27 7 37 8C45 9 50 15 51 23C58 25 60 31 59 37C58 44 53 48 46 48H17Z",
  twin: "M9 32C9 19 18 10 29 10C36 10 41 14 44 20C47 14 51 12 55 15C59 18 60 24 59 31C58 45 49 54 39 54C32 54 27 51 24 46C21 52 16 55 12 52C8 49 8 41 9 32Z",
  capsule: "M20 8H43C52 8 58 15 58 24V38C58 48 51 55 42 55H21C12 55 6 48 6 39V24C6 15 12 8 20 8Z",
  triangle: "M29 7C31 3 37 3 39 7L59 46C61 51 58 56 52 56H12C6 56 3 51 6 46L29 7Z",
  square: "M17 6H47C54 6 59 11 59 18V46C59 53 54 58 47 58H17C10 58 5 53 5 46V18C5 11 10 6 17 6Z",
};

const eyeCenterByShape: Readonly<Record<AvatarShape, { x: number; y: number }>> = {
  orb: { x: 32, y: 32 },
  drop: { x: 32, y: 36 },
  cloud: { x: 32, y: 31 },
  twin: { x: 33, y: 32 },
  capsule: { x: 32, y: 32 },
  triangle: { x: 32, y: 39 },
  square: { x: 32, y: 32 },
};

function motionSeed(identity: string): number {
  let hash = 2166136261;
  for (let index = 0; index < identity.length; index += 1) {
    hash ^= identity.charCodeAt(index);
    hash = Math.imul(hash, 16777619);
  }
  return hash >>> 0;
}

function AvatarArt({
  activity,
  shape,
  motionActive,
  svgRef,
}: {
  activity: AvatarActivity;
  shape: AvatarShape;
  motionActive: boolean;
  svgRef?: Ref<SVGSVGElement>;
}) {
  const center = eyeCenterByShape[shape];
  return (
    <svg ref={svgRef} className="avatar-art" data-avatar-state={activity} data-motion-active={motionActive} viewBox="0 0 64 64" focusable="false" aria-hidden="true">
      <g className="avatar-body-motion">
        <path className="avatar-body" d={avatarShapePath[shape]} />
        <g className="avatar-face" transform={`translate(${center.x} ${center.y})`}>
          <g className="avatar-eyes-motion">
            <rect className="avatar-eye avatar-eye-left" x="-6.9" y="-5.45" width="4.2" height="10.9" rx="2.1" />
            <rect className="avatar-eye avatar-eye-right" x="2.7" y="-5.45" width="4.2" height="10.9" rx="2.1" />
            <path className="avatar-closed-eye avatar-closed-eye-left" d="M-6.9 -0.8Q-4.8 1.5 -2.7 -0.8" />
            <path className="avatar-closed-eye avatar-closed-eye-right" d="M2.7 -0.8Q4.8 1.5 6.9 -0.8" />
            <circle className="avatar-wait-eye avatar-wait-eye-left" cx="-4.8" cy="0" r="2.15" />
            <circle className="avatar-wait-eye avatar-wait-eye-right" cx="4.8" cy="0" r="2.15" />
          </g>
        </g>
        <path className="avatar-mouth" d={`M${center.x - 2.2} ${center.y + 8.6}Q${center.x} ${center.y + 10.2} ${center.x + 2.2} ${center.y + 8.6}`} />
      </g>
      <g className="avatar-state-cue" aria-hidden="true">
        <circle className="avatar-state-dot" cx="53" cy="11" r="3" />
        <circle className="avatar-state-ring" cx="32" cy="32" r="29" />
        <g className="avatar-complete-mark"><circle cx="50" cy="49" r="8" /><path d="M46 49L49 52L54 46" /></g>
      </g>
    </svg>
  );
}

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
  previewAvatar?: { shape: AvatarShape; color: string; tone?: string };
  activitySource?: "runtime" | "preview";
}) {
  const presentation = previewAvatar ?? avatarPresentation(teammate.profile.avatar);
  const currentActivity = activity ?? (teammate.archived ? "offline" : teammate.generating ? "thinking" : teammate.active_objectives ? "working" : "idle");
  const { ref, motionActive } = useMotionVisibility();
  const seed = motionSeed(teammate.id) % 4;
  const previousActivity = useRef(currentActivity);
  const transitionId = useRef(0);
  const [outgoing, setOutgoing] = useState<{ activity: AvatarActivity; id: number } | null>(null);

  useLayoutEffect(() => {
    if (!motionActive) {
      previousActivity.current = currentActivity;
      setOutgoing(null);
      return;
    }
    if (previousActivity.current === currentActivity) return;
    const lastActivity = previousActivity.current;
    previousActivity.current = currentActivity;
    transitionId.current += 1;
    setOutgoing({ activity: lastActivity, id: transitionId.current });
  }, [currentActivity, motionActive]);

  function finishOutgoing(event: ReactAnimationEvent<HTMLSpanElement>, id: number) {
    if (event.animationName === "avatar-state-exit") setOutgoing((current) => current?.id === id ? null : current);
  }

  return (
    <span
      className={`avatar avatar-${size}`}
      data-avatar-color={presentation.tone ?? avatarPresentation(teammate.profile.avatar).tone}
      data-avatar-shape={presentation.shape}
      data-avatar-state={currentActivity}
      data-activity-source={activitySource}
      data-motion-variant={seed}
      data-motion-active={motionActive}
      aria-hidden="true"
    >
      {outgoing ? <span key={outgoing.id} className="avatar-transition-layer avatar-transition-exit" onAnimationEnd={(event) => finishOutgoing(event, outgoing.id)}><AvatarArt activity={outgoing.activity} shape={presentation.shape} motionActive={false} /></span> : null}
      <span key={outgoing?.id ?? 0} className="avatar-transition-layer avatar-transition-current" data-transition-active={Boolean(outgoing)}>
        <AvatarArt activity={currentActivity} shape={presentation.shape} motionActive={motionActive} svgRef={ref} />
      </span>
    </span>
  );
});
