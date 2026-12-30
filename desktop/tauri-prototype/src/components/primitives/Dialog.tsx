import { useEffect, useRef, useState } from "react";
import { X } from "lucide-react";
import type { ReactNode } from "react";
import { useExitPresence } from "../../hooks/useExitPresence";
import { Dialog as RakazoDialog, DialogClose, DialogContent, DialogDescription, DialogHeader, DialogTitle } from "../../vendor/rakazo/ui-web";

const dialogExitDurationMs = 180;

/** Rakazo's Base UI dialog handles focus trapping, restoration, Escape and backdrop dismissal. */
export function Dialog({
  title,
  description,
  onClose,
  children,
  className = "",
  size = "default",
}: {
  title: string;
  description?: string;
  onClose: () => void;
  children: (requestClose: () => void) => ReactNode;
  className?: string;
  size?: "default" | "md" | "lg" | "xl" | "2xl";
}) {
  const closeNotifiedRef = useRef(false);
  const [open, setOpen] = useState(true);
  const mounted = useExitPresence(open, dialogExitDurationMs);

  useEffect(() => {
    if (open) {
      closeNotifiedRef.current = false;
      return;
    }
    if (!mounted && !closeNotifiedRef.current) {
      closeNotifiedRef.current = true;
      onClose();
    }
  }, [mounted, onClose, open]);

  const requestClose = () => setOpen(false);
  if (!mounted) return null;

  return (
    <RakazoDialog open={open} onOpenChange={setOpen}>
      <DialogContent
        size={size}
        showCloseButton={false}
        overlayClassName="dialog-overlay"
        className={`dialog-panel ${className}`}
      >
        <DialogHeader className="dialog-header">
          <div>
            <DialogTitle className="dialog-title">{title}</DialogTitle>
            {description ? <DialogDescription className="dialog-description">{description}</DialogDescription> : null}
          </div>
          <DialogClose render={<button type="button" className="dialog-close-control" aria-label="Close dialog" title="Close dialog" />}>
            <X size={16} strokeWidth={1.7} aria-hidden="true" />
          </DialogClose>
        </DialogHeader>
        {children(requestClose)}
      </DialogContent>
    </RakazoDialog>
  );
}
