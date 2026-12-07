import { AlertTriangle, CheckCircle2, Info, X, XCircle } from "lucide-preact";
import { useToastStore } from "@/store/useToastStore";
import styles from "@/styles/ui/Toast.module.css";

export function ToastContainer() {
  const { toasts, dismissToast } = useToastStore();

  if (toasts.length === 0) return null;

  return (
    <div class={styles.stack} role="status" aria-live="polite">
      {toasts.map((item) => {
        const icon =
          item.tone === "success" ? (
            <CheckCircle2 size={16} class={styles.iconSuccess} />
          ) : item.tone === "error" ? (
            <XCircle size={16} class={styles.iconError} />
          ) : item.tone === "warning" ? (
            <AlertTriangle size={16} class={styles.iconWarning} />
          ) : (
            <Info size={16} class={styles.iconInfo} />
          );

        return (
          <div key={item.id} class={`${styles.toast} ${styles[item.tone]}`}>
            {icon}
            <div class={styles.body}>
              <div class={styles.title}>{item.title}</div>
              {item.description && (
                <div class={styles.desc}>{item.description}</div>
              )}
            </div>
            <button
              type="button"
              class={styles.closeBtn}
              onClick={() => dismissToast(item.id)}
              aria-label="Dismiss notification"
            >
              <X size={14} />
            </button>
          </div>
        );
      })}
    </div>
  );
}
