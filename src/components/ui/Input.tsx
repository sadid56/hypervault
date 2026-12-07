import type { ComponentChildren, HTMLAttributes } from "preact";
import styles from "@/styles/ui/Input.module.css";

export interface InputProps
  extends Omit<HTMLAttributes<HTMLInputElement>, "label"> {
  label?: ComponentChildren;
  hint?: ComponentChildren;
  error?: string | null;
  mono?: boolean;
  rightElement?: ComponentChildren;
  value?: string;
  type?: string;
  placeholder?: string;
  disabled?: boolean;
  autoFocus?: boolean;
}

export function Input({
  label,
  hint,
  error,
  mono = false,
  rightElement,
  class: className,
  ...rest
}: InputProps) {
  return (
    <div class={styles.field}>
      {label && <label class={styles.label}>{label}</label>}
      <div class={styles.row}>
        <input
          class={`${styles.input} ${mono ? styles.mono : ""} ${className ?? ""}`}
          {...rest}
        />
        {rightElement}
      </div>
      {hint && <span class={styles.hint}>{hint}</span>}
      {error && <span class={styles.error}>{error}</span>}
    </div>
  );
}
