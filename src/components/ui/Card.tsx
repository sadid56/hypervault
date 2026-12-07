import type { ComponentChildren } from "preact";
import styles from "@/styles/ui/Card.module.css";

export interface CardProps {
  title?: string;
  subtitle?: string;
  actions?: ComponentChildren;
  class?: string;
  children: ComponentChildren;
}

export function Card({
  title,
  subtitle,
  actions,
  class: className,
  children,
}: CardProps) {
  return (
    <div class={`${styles.card} ${className ?? ""}`}>
      {(title || actions) && (
        <div class={styles.header}>
          <div>
            {title && <h3 class={styles.title}>{title}</h3>}
            {subtitle && <div class={styles.subtitle}>{subtitle}</div>}
          </div>
          {actions}
        </div>
      )}
      {children}
    </div>
  );
}
