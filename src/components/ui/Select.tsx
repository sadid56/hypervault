import type { ComponentChildren, HTMLAttributes } from "preact";
import styles from "@/styles/ui/Select.module.css";

export interface SelectOption {
  value: string;
  label: string;
}

export interface SelectProps
  extends Omit<HTMLAttributes<HTMLSelectElement>, "label"> {
  label?: ComponentChildren;
  options: SelectOption[];
  value?: string;
  disabled?: boolean;
}

export function Select({
  label,
  options,
  class: className,
  ...rest
}: SelectProps) {
  return (
    <div class={styles.field}>
      {label && <label class={styles.label}>{label}</label>}
      <select class={`${styles.select} ${className ?? ""}`} {...rest}>
        {options.map((opt) => (
          <option key={opt.value} value={opt.value}>
            {opt.label}
          </option>
        ))}
      </select>
    </div>
  );
}
