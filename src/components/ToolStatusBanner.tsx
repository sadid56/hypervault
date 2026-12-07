import { AlertTriangle, RefreshCw, Settings } from "lucide-preact";
import type { ToolsStatus } from "@/types";
import { Button } from "@/components/ui";
import styles from "@/styles/ToolStatusBanner.module.css";

interface ToolStatusBannerProps {
  status: ToolsStatus;
  onRefresh: () => void;
  onOpenSettings: () => void;
}

export function ToolStatusBanner({
  status,
  onRefresh,
  onOpenSettings,
}: ToolStatusBannerProps) {
  const missing: string[] = [];
  if (!status.mongodump.found) missing.push("mongodump");
  if (!status.mongorestore.found) missing.push("mongorestore");

  if (missing.length === 0) return null;

  return (
    <div class={styles.banner} role="alert">
      <div class={styles.left}>
        <AlertTriangle size={16} class={styles.icon} />
        <div>
          <div class={styles.title}>
            Missing MongoDB Database Tools ({missing.join(", ")})
          </div>
          <div class={styles.desc}>
            Install MongoDB Database Tools or configure custom binary paths in
            Settings. Backup &amp; Restore are disabled until resolved.
          </div>
          <code class={styles.cmd}>{status.installHint}</code>
        </div>
      </div>
      <div class={styles.actions}>
        <Button
          variant="secondary"
          size="sm"
          leftIcon={<Settings size={13} />}
          onClick={onOpenSettings}
        >
          Settings
        </Button>
        <Button
          variant="secondary"
          size="sm"
          leftIcon={<RefreshCw size={13} />}
          onClick={onRefresh}
        >
          Re-check
        </Button>
      </div>
    </div>
  );
}
