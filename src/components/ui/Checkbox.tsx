import type { ComponentChildren } from "preact";
import { Check } from "lucide-preact";
import styles from "@/styles/ui/Checkbox.module.css";

export interface CheckboxProps {
  checked: boolean;
  onChange: (checked: boolean) => void;
  label: ComponentChildren;
  description?: ComponentChildren;
  disabled?: boolean;
}

export function Checkbox({
  checked,
  onChange,
  label,
  description,
  disabled = false,
}: CheckboxProps) {
  return (
    <label
      class={`${styles.row} ${checked ? styles.rowChecked : ""} ${
        disabled ? styles.disabled : ""
      }`}
    >
      <input
        type="checkbox"
        class={styles.nativeInput}
        checked={checked}
        disabled={disabled}
        onChange={(e) => onChange((e.target as HTMLInputElement).checked)}
      />
      <span class={`${styles.box} ${checked ? styles.boxChecked : ""}`}>
        {checked && <Check size={11} strokeWidth={3} />}
      </span>
      <span class={styles.content}>
        <span class={styles.label}>{label}</span>
        {description && <span class={styles.desc}>{description}</span>}
      </span>
    </label>
  );
}
