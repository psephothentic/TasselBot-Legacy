/* Source: Old Tassel packages/ui-web/src/tassel-avatar.tsx, Apache-2.0. See ../UPSTREAM.md. */
import type { TasselAvatarState } from "../core/avatars/tassel-avatar";
import { resolveTasselShape, TASSEL_SHAPE_VIEWBOX, tasselEyeInk } from "../core/avatars/tassel-avatar";
import { memo, useId } from "react";
import { useAvatarMotionVisibility } from "../../rakazo/ui-web/hooks/use-avatar-motion-visibility";
import { cn } from "../../rakazo/ui-web/lib/utils";
import "./tassel-avatar.css";

export interface TasselAvatarProps {
  shapeId: string;
  color: string;
  size?: number;
  state?: TasselAvatarState;
  interactive?: boolean;
  motion?: boolean;
  className?: string;
}

/**
 * Renders one of the 13 Tassel/Nightshift mascot silhouettes with subtle clay shading
 * and truthful runtime animations (idle, thinking, working, speaking, waiting, offline).
 */
export const TasselAvatar = memo(function TasselAvatar({
  shapeId,
  color,
  size = 32,
  state = "idle",
  interactive = false,
  motion = true,
  className = "",
}: TasselAvatarProps) {
  const { ref, visible, reducedMotion } = useAvatarMotionVisibility<SVGSVGElement>(motion && size >= 24);
  const uid = useId();
  const sheenId = `tassel-sheen-${uid}`;
  const shadowId = `tassel-shadow-${uid}`;
  const shape = resolveTasselShape(shapeId);
  const { x: cx, y: cy } = shape.eyeCenter;
  const eyeOffset = 7.5;
  const leftX = cx - eyeOffset;
  const rightX = cx + eyeOffset;
  const eyeInk = tasselEyeInk(color);
  const canAnimate = motion && size >= 24 && !reducedMotion;

  return (
    <svg
      ref={ref}
      viewBox={TASSEL_SHAPE_VIEWBOX}
      aria-hidden="true"
      data-testid="tassel-avatar"
      data-shape={shape.id}
      data-state={state}
      data-motion-active={canAnimate}
      data-paused={!visible || reducedMotion || !motion}
      className={cn(
        "tassel-avatar overflow-visible select-none",
        interactive && "tassel-avatar-interactive",
        className,
      )}
      style={{ width: size, height: size, flex: "none" }}
    >
      <defs>
        <linearGradient id={sheenId} x1="15%" y1="10%" x2="88%" y2="92%">
          <stop offset="0%" stopColor="white" stopOpacity="0.30" />
          <stop offset="52%" stopColor="white" stopOpacity="0.02" />
          <stop offset="100%" stopColor="black" stopOpacity="0.09" />
        </linearGradient>
        <filter id={shadowId} x="-18%" y="-18%" width="136%" height="142%">
          <feDropShadow dx="0" dy="2.2" stdDeviation="2.4" floodColor="black" floodOpacity="0.16" />
        </filter>
      </defs>

      <g className="tassel-avatar-stage" data-state={state}>
        <g
          className="tassel-avatar-body"
          data-state={canAnimate ? state : "static"}
          filter={size >= 40 ? `url(#${shadowId})` : undefined}
        >
          <path d={shape.path} fill={color} />
          <path d={shape.path} fill={`url(#${sheenId})`} />

          <AvatarEyes
            state={state}
            cx={cx}
            cy={cy}
            leftX={leftX}
            rightX={rightX}
            ink={eyeInk}
            animate={canAnimate}
          />
        </g>

        {canAnimate && size >= 24 ? <AvatarStateCue state={state} color={color} /> : null}
      </g>
    </svg>
  );
});

function AvatarEyes({
  state,
  cx,
  cy,
  leftX,
  rightX,
  ink,
  animate,
}: {
  state: TasselAvatarState;
  cx: number;
  cy: number;
  leftX: number;
  rightX: number;
  ink: string;
  animate: boolean;
}) {
  if (state === "speaking") {
    return (
      <g
        fill="none"
        stroke={ink}
        strokeWidth={4.2}
        strokeLinecap="round"
        strokeLinejoin="round"
      >
        <path d={`M ${leftX - 4.2} ${cy + 2} Q ${leftX} ${cy - 5} ${leftX + 4.2} ${cy + 2}`} />
        <path d={`M ${rightX - 4.2} ${cy + 2} Q ${rightX} ${cy - 5} ${rightX + 4.2} ${cy + 2}`} />
      </g>
    );
  }

  if (state === "working") {
    return (
      <g fill={ink}>
        <rect
          x={leftX - 3.2}
          y={cy - 6.8}
          width={6.4}
          height={13.6}
          rx={3.2}
          transform={`rotate(24 ${leftX} ${cy})`}
        />
        <rect
          x={rightX - 3.2}
          y={cy - 6.8}
          width={6.4}
          height={13.6}
          rx={3.2}
          transform={`rotate(-24 ${rightX} ${cy})`}
        />
      </g>
    );
  }

  if (state === "waiting") {
    return (
      <g fill={ink}>
        <circle cx={leftX} cy={cy} r={3.9} />
        <circle cx={rightX} cy={cy} r={3.9} />
      </g>
    );
  }

  if (state === "offline") {
    return (
      <g fill={ink} opacity={0.85}>
        <rect x={leftX - 5.2} y={cy - 2.3} width={10.4} height={4.6} rx={2.3} />
        <rect x={rightX - 5.2} y={cy - 2.3} width={10.4} height={4.6} rx={2.3} />
      </g>
    );
  }

  const eyeClass =
    animate && state === "thinking"
      ? "tassel-avatar-eyes-thinking"
      : animate && state === "idle"
        ? "tassel-avatar-eyes-idle"
        : undefined;

  return (
    <g fill={ink} className={eyeClass} style={{ transformOrigin: `${cx}px ${cy}px` }}>
      <rect x={leftX - 3.25} y={cy - 8.5} width={6.5} height={17} rx={3.25} />
      <rect x={rightX - 3.25} y={cy - 8.5} width={6.5} height={17} rx={3.25} />
    </g>
  );
}

function AvatarStateCue({ state, color }: { state: TasselAvatarState; color: string }) {
  if (state === "thinking") {
    return (
      <g>
        <circle cx={81} cy={17} r={3.2} fill={color} className="tassel-think-dot-1" />
        <circle cx={90} cy={8} r={4.8} fill={color} className="tassel-think-dot-2" />
      </g>
    );
  }

  if (state === "working") {
    return (
      <g className="tassel-work-arc">
        <path
          d="M 79 14 A 45 45 0 0 1 95 45"
          fill="none"
          stroke={color}
          strokeWidth={3.5}
          strokeLinecap="round"
        />
      </g>
    );
  }

  if (state === "speaking") {
    return (
      <g fill={color}>
        <rect x={92} y={40} width={3.6} height={18} rx={1.8} className="tassel-speak-bar-1" />
        <rect x={98.5} y={32} width={3.6} height={34} rx={1.8} className="tassel-speak-bar-2" />
        <rect x={105} y={42} width={3.6} height={14} rx={1.8} className="tassel-speak-bar-3" />
      </g>
    );
  }

  if (state === "waiting") {
    return (
      <g className="tassel-wait-dot">
        <circle cx={78} cy={20} r={8.2} className="fill-dialog" />
        <circle cx={78} cy={20} r={5.8} className="fill-warning" />
      </g>
    );
  }

  return null;
}
