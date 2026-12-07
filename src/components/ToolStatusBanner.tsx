import { useState } from "preact/hooks";
import { AlertTriangle, Download, RefreshCw, Settings } from "lucide-preact";
import { api } from "@/api";
import { Button } from "@/components/ui";
import styles from "@/styles/ToolStatusBanner.module.css";
import type { ToolsStatus } from "@/types";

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
  const [installing, setInstalling] = useState(false);
  const [installError, setInstallError] = useState<string | null>(null);

  const missing: string[] = [];
  if (!status.mongodump.found) missing.push("mongodump");
  if (!status.mongorestore.found) missing.push("mongorestore");

  if (missing.length === 0) return null;

  const handleInstallBuiltin = async () => {
    setInstalling(true);
    setInstallError(null);
    try {
      await api.installBuiltinTools();
      onRefresh();
    } catch (err) {
      setInstallError(String(err));
    } finally {
      setInstalling(false);
    }
  };

  return (
    <div class={styles.banner} role="alert">
      <div class={styles.left}>
        <AlertTriangle size={16} class={styles.icon} />
        <div>
          <div class={styles.title}>
            MongoDB Database Tools Not Found ({missing.join(", ")})
          </div>
          <div class={styles.desc}>
            Click <strong>Install Built-in Tools</strong> to download official
            MongoDB Database Tools directly into HyperVault (no separate install
            needed), or set a custom binary path in Settings.
          </div>
          {installError && (
            <div class={styles.desc} style={{ color: "var(--danger)" }}>
              {installError}
            </div>
          )}
        </div>
      </div>
      <div class={styles.actions}>
        <Button
          variant="primary"
          size="sm"
          leftIcon={<Download size={13} />}
          disabled={installing}
          onClick={() => void handleInstallBuiltin()}
        >
          {installing ? "Installing..." : "Install Built-in Tools"}
        </Button>
        <Button
          variant="secondary"
          size="sm"
          leftIcon={<Settings size={13} />}
          disabled={installing}
          onClick={onOpenSettings}
        >
          Settings
        </Button>
        <Button
          variant="secondary"
          size="sm"
          leftIcon={<RefreshCw size={13} />}
          disabled={installing}
          onClick={onRefresh}
        >
          Re-check
        </Button>
      </div>
    </div>
  );
}
