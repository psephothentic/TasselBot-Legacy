import { ChevronDown } from "lucide-react";
import type { ReactNode } from "react";
import { DropdownMenu, DropdownMenuContent, DropdownMenuItem, DropdownMenuTrigger } from "../../vendor/rakazo/ui-web";
import { IconButton } from "./IconButton";

export type MenuAction = { label: string; onSelect: () => void };

/** Rakazo's Base UI menu owns focus, dismissal and collision-aware placement. */
export function ActionMenu({
  label,
  actions,
  children,
}: {
  label: string;
  actions: readonly MenuAction[];
  children?: ReactNode;
}) {
  return (
    <DropdownMenu>
      <DropdownMenuTrigger render={<IconButton label={label}>{children ?? <ChevronDown size={15} strokeWidth={1.8} aria-hidden="true" />}</IconButton>} />
      <DropdownMenuContent align="end" side="bottom" className="rakazo-menu-panel">
        {actions.map((action) => (
          <DropdownMenuItem key={action.label} className="menu-item" onClick={action.onSelect}>
            {action.label}
          </DropdownMenuItem>
        ))}
      </DropdownMenuContent>
    </DropdownMenu>
  );
}
