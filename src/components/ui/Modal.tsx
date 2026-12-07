import type { ComponentChildren } from "preact";
import { X } from "lucide-preact";
import styles from "@/styles/ui/Modal.module.css";

export interface ModalProps {
  title: string;
  icon?: ComponentChildren;
  variant?: "default" | "danger";
  onClose: () => void;
  footerLeft?: ComponentChildren;
  footerRight?: ComponentChildren;
  children: ComponentChildren;
}

export function Modal({
  title,
  icon,
  variant = "default",
  onClose,
  footerLeft,
  footerRight,
  children,
}: ModalProps) {
  const isDanger = variant === "danger";

  return (
    <div class={styles.backdrop} onClick={onClose}>
      <div
        class={`${styles.modal} ${isDanger ? styles.modalDanger : ""}`}
        onClick={(e) => e.stopPropagation()}
      >
        <div
          class={`${styles.header} ${isDanger ? styles.headerDanger : ""}`}
        >
          <h3 class={`${styles.title} ${isDanger ? styles.titleDanger : ""}`}>
            {icon}
            {title}
          </h3>
          <button type="button" class={styles.closeBtn} onClick={onClose}>
            <X size={16} />
          </button>
        </div>

        <div class={styles.body}>{children}</div>

        {(footerLeft || footerRight) && (
          <div class={styles.footer}>
            {footerLeft}
            {footerRight && <div class={styles.footerRight}>{footerRight}</div>}
          </div>
        )}
      </div>
    </div>
  );
}
