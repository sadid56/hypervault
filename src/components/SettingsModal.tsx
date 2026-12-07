import { useState } from "preact/hooks";
import { api } from "@/api";
import type { AppSettings, ToolsStatus } from "@/types";
import { Badge, Button, Input, Modal } from "@/components/ui";

interface SettingsModalProps {
  settings: AppSettings;
  toolsStatus: ToolsStatus | null;
  onClose: () => void;
  onSave: (settings: AppSettings) => Promise<void>;
}

export function SettingsModal({
  settings,
  toolsStatus,
  onClose,
  onSave,
}: SettingsModalProps) {
  const [mongodumpPath, setMongodumpPath] = useState(
    settings.mongodumpPath ?? ""
  );
  const [mongorestorePath, setMongorestorePath] = useState(
    settings.mongorestorePath ?? ""
  );
  const [defaultOutputDir, setDefaultOutputDir] = useState(
    settings.defaultOutputDir ?? ""
  );
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const handleBrowseDir = async () => {
    const dir = await api.pickFolder(defaultOutputDir || null);
    if (dir) setDefaultOutputDir(dir);
  };

  const handleSubmit = async (e?: Event) => {
    e?.preventDefault();
    setSaving(true);
    setError(null);
    try {
      await onSave({
        mongodumpPath: mongodumpPath.trim() || null,
        mongorestorePath: mongorestorePath.trim() || null,
        defaultOutputDir: defaultOutputDir.trim() || null,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <Modal
      title="Settings"
      onClose={onClose}
      footerRight={
        <>
          <Button
            variant="secondary"
            size="sm"
            disabled={saving}
            onClick={onClose}
          >
            Cancel
          </Button>
          <Button
            variant="primary"
            size="sm"
            disabled={saving}
            onClick={() => void handleSubmit()}
          >
            {saving ? "Saving..." : "Save Settings"}
          </Button>
        </>
      }
    >
      <form
        onSubmit={(e) => void handleSubmit(e)}
        style={{ display: "flex", flexDirection: "column", gap: "14px" }}
      >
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

        {toolsStatus && (
          <div
            style={{
              display: "flex",
              flexDirection: "column",
              gap: "8px",
              padding: "10px 12px",
              borderRadius: "var(--radius-sm)",
              background: "var(--bg-app)",
              border: "1px solid var(--border-subtle)",
              fontSize: "12px",
            }}
          >
            <div style={{ display: "flex", justifyContent: "space-between" }}>
              <span>mongodump</span>
              <Badge tone={toolsStatus.mongodump.found ? "success" : "danger"}>
                {toolsStatus.mongodump.found
                  ? toolsStatus.mongodump.version ||
                    toolsStatus.mongodump.path ||
                    "Found"
                  : "Not found"}
              </Badge>
            </div>
            <div style={{ display: "flex", justifyContent: "space-between" }}>
              <span>mongorestore</span>
              <Badge
                tone={toolsStatus.mongorestore.found ? "success" : "danger"}
              >
                {toolsStatus.mongorestore.found
                  ? toolsStatus.mongorestore.version ||
                    toolsStatus.mongorestore.path ||
                    "Found"
                  : "Not found"}
              </Badge>
            </div>
          </div>
        )}

        <Input
          label={
            <>
              Custom <code>mongodump</code> Path (optional)
            </>
          }
          mono
          type="text"
          placeholder="Auto-detected from PATH / OS defaults"
          value={mongodumpPath}
          onInput={(e) => setMongodumpPath((e.target as HTMLInputElement).value)}
        />

        <Input
          label={
            <>
              Custom <code>mongorestore</code> Path (optional)
            </>
          }
          mono
          type="text"
          placeholder="Auto-detected from PATH / OS defaults"
          value={mongorestorePath}
          onInput={(e) =>
            setMongorestorePath((e.target as HTMLInputElement).value)
          }
        />

        <Input
          label="Default Backup Directory"
          mono
          type="text"
          placeholder="Select folder..."
          value={defaultOutputDir}
          onInput={(e) =>
            setDefaultOutputDir((e.target as HTMLInputElement).value)
          }
          rightElement={
            <Button
              variant="secondary"
              size="sm"
              onClick={() => void handleBrowseDir()}
            >
              Browse
            </Button>
          }
        />
      </form>
    </Modal>
  );
}
