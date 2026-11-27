import { useEffect, useId, useRef, type ReactNode } from "react";
import { Icon } from "../icons/Icon";

interface ModalProps {
  open: boolean;
  title: string;
  description?: string;
  onClose: () => void;
  children?: ReactNode;
  footer?: ReactNode;
  /** "drawer" slides in from the right; "wide" fits builders and previews. */
  variant?: "default" | "drawer" | "wide";
}

/** Native <dialog> modal: focus trapping and Escape handling come from the browser. */
export function Modal({ open, title, description, onClose, children, footer, variant = "default" }: ModalProps) {
  const ref = useRef<HTMLDialogElement>(null);
  const titleId = useId();
  const descriptionId = useId();

  useEffect(() => {
    const dialog = ref.current;
    if (!dialog) return;
    // showModal focuses the first control (the close button); focusMarked below overrides it.
    if (open && !dialog.open) dialog.showModal();
    if (!open && dialog.open) dialog.close();
    if (!open) return;

    // Multi-step dialogs swap their content; focus each newly shown marked field once.
    const focused = new WeakSet<Element>();
    const focusMarked = () => {
      const target = dialog.querySelector<HTMLElement>("[data-autofocus]");
      if (target && !focused.has(target)) {
        focused.add(target);
        target.focus();
      }
    };
    focusMarked();
    const observer = new MutationObserver(focusMarked);
    observer.observe(dialog, { childList: true, subtree: true });
    return () => observer.disconnect();
  }, [open]);

  return (
    <dialog
      ref={ref}
      className={`modal${variant !== "default" ? ` modal-${variant}` : ""}`}
      aria-labelledby={titleId}
      aria-describedby={description ? descriptionId : undefined}
      onClose={onClose}
      onClick={(event) => {
        if (event.target === event.currentTarget) onClose();
      }}
    >
      {open && (
        <div className="modal-body">
          <header className="modal-header">
            <div>
              <h2 className="modal-title" id={titleId}>
                {title}
              </h2>
              {description && (
                <p className="modal-description" id={descriptionId}>
                  {description}
                </p>
              )}
            </div>
            <button className="icon-button" type="button" aria-label="Close" onClick={onClose}>
              <Icon name="close" className="btn-icon" />
            </button>
          </header>
          {children}
          {footer && <footer className="modal-footer">{footer}</footer>}
        </div>
      )}
    </dialog>
  );
}
