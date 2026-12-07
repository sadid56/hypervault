import styles from "@/styles/ui/ProgressBar.module.css";

export interface ProgressBarProps {
  value: number;
  indeterminate?: boolean;
  tone?: "accent" | "success" | "danger";
  label?: string;
  meta?: string;
}

export function ProgressBar({
  value,
  indeterminate = false,
  tone = "accent",
  label,
  meta,
}: ProgressBarProps) {
  const clamped = Math.max(0, Math.min(100, value));
  const toneClass =
    tone === "success"
      ? styles.fillSuccess
      : tone === "danger"
      ? styles.fillDanger
      : "";

  return (
    <div class={styles.wrap}>
      {(label || meta) && (
        <div class={styles.top}>
          <span class={styles.label}>{label}</span>
          <div class={styles.stats}>
            {meta && <span>{meta}</span>}
            {!indeterminate && (
              <span class={styles.pct}>{clamped.toFixed(0)}%</span>
            )}
          </div>
        </div>
      )}
      <div
        class={styles.track}
        role="progressbar"
        aria-valuenow={indeterminate ? undefined : Math.round(clamped)}
        aria-valuemin={0}
        aria-valuemax={100}
      >
        <div
          class={`${styles.fill} ${toneClass} ${
            indeterminate ? styles.fillIndeterminate : ""
          }`}
          style={indeterminate ? undefined : { width: `${clamped}%` }}
        />
      </div>
    </div>
  );
}
