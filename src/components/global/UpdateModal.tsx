import { Download, ExternalLink, RefreshCw, Sparkles } from "lucide-preact";
import type { UpdateInfo } from "@/hooks/useAutoUpdater";
import { Badge, Button, Modal } from "@/components/ui";

interface UpdateModalProps {
  currentVersion: string;
  checking: boolean;
  updateAvailable: boolean;
  updateInfo: UpdateInfo | null;
  installing: boolean;
  downloadProgress: number;
  error: string | null;
  onCheck: () => void;
  onInstall: () => void;
  onClose: () => void;
}

export function UpdateModal({
  currentVersion,
  checking,
  updateAvailable,
  updateInfo,
  installing,
  downloadProgress,
  error,
  onCheck,
  onInstall,
  onClose,
}: UpdateModalProps) {
  return (
    <Modal
      title="Software Updates"
      icon={<Sparkles size={16} />}
      onClose={onClose}
      footerRight={
        <>
          <Button variant="secondary" size="sm" onClick={onClose}>
            Close
          </Button>
          {updateAvailable && updateInfo ? (
            <Button
              variant="primary"
              size="sm"
              disabled={installing}
              onClick={onInstall}
              leftIcon={
                updateInfo.canAutoInstall ? (
                  <Download size={14} />
                ) : (
                  <ExternalLink size={14} />
                )
              }
            >
              {installing
                ? `Installing (${downloadProgress}%)...`
                : updateInfo.canAutoInstall
                ? `Install v${updateInfo.version}`
                : `Download v${updateInfo.version}`}
            </Button>
          ) : (
            <Button
              variant="primary"
              size="sm"
              disabled={checking}
              onClick={onCheck}
              leftIcon={<RefreshCw size={13} />}
            >
              {checking ? "Checking..." : "Check Again"}
            </Button>
          )}
        </>
      }
    >
      <div style={{ display: "flex", alignItems: "center", gap: "8px" }}>
        <span>Installed version:</span>
        <Badge tone="accent">v{currentVersion}</Badge>
      </div>

      {error && (
        <div
          style={{
            padding: "8px 10px",
            borderRadius: "var(--radius-sm)",
            background: "var(--danger-soft)",
            color: "var(--danger)",
            fontSize: "12px",
          }}
        >
          {error}
        </div>
      )}

      {updateAvailable && updateInfo ? (
        <div style={{ display: "flex", flexDirection: "column", gap: "8px" }}>
          <div style={{ fontWeight: 600 }}>
            Bakvo v{updateInfo.version} is available!
          </div>
          {updateInfo.body && (
            <pre
              style={{
                margin: 0,
                padding: "10px",
                borderRadius: "var(--radius-sm)",
                background: "var(--bg-app)",
                border: "1px solid var(--border-subtle)",
                fontSize: "11.5px",
                maxHeight: "180px",
                overflowY: "auto",
                whiteSpace: "pre-wrap",
              }}
            >
              {updateInfo.body}
            </pre>
          )}
        </div>
      ) : (
        <div style={{ color: "var(--text-secondary)", fontSize: "12.5px" }}>
          {checking
            ? "Checking GitHub Releases for updates..."
            : "You are running the latest version of Bakvo."}
        </div>
      )}
    </Modal>
  );
}
