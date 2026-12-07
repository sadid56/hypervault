import type { ComponentChildren } from "preact";
import styles from "@/styles/ui/Badge.module.css";

export type BadgeTone =
  | "local"
  | "staging"
  | "production"
  | "success"
  | "warning"
  | "danger"
  | "accent";

export interface BadgeProps {
  tone?: BadgeTone;
  uppercase?: boolean;
  children: ComponentChildren;
}

export function Badge({
  tone = "accent",
  uppercase = false,
  children,
}: BadgeProps) {
  return (
    <span
      class={`${styles.badge} ${styles[tone]} ${
        uppercase ? styles.upper : ""
      }`}
    >
      {children}
    </span>
  );
}
