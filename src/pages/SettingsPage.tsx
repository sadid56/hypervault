import { useEffect, useState } from "preact/hooks";
import { Download, ExternalLink, FolderOpen, RefreshCw, Save, Sparkles } from "lucide-preact";
import { api } from "@/api";
import { Badge, Button, Card, Input, ProgressBar } from "@/components/ui";
import type { useAutoUpdater } from "@/hooks/useAutoUpdater";
import { useAppStore } from "@/store/useAppStore";
import styles from "@/styles/SettingsPage.module.css";

interface SettingsPageProps {
  updater: ReturnType<typeof useAutoUpdater>;
}

export function SettingsPage({ updater }: SettingsPageProps) {
  const { settings, toolsStatus, saveSettings, refreshTools } = useAppStore();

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
  const [savedNotice, setSavedNotice] = useState(false);
  const [error, setError] = useState<string | null>(null);

  useEffect(() => {
    setMongodumpPath(settings.mongodumpPath ?? "");
    setMongorestorePath(settings.mongorestorePath ?? "");
    setDefaultOutputDir(settings.defaultOutputDir ?? "");
  }, [settings]);

  const handleBrowseDir = async () => {
    const dir = await api.pickFolder(defaultOutputDir || null);
    if (dir) setDefaultOutputDir(dir);
  };

  const handleSave = async (e?: Event) => {
    e?.preventDefault();
    setSaving(true);
    setSavedNotice(false);
    setError(null);

    try {
      await saveSettings({
        mongodumpPath: mongodumpPath.trim() || null,
        mongorestorePath: mongorestorePath.trim() || null,
        defaultOutputDir: defaultOutputDir.trim() || null,
      });
      setSavedNotice(true);
      setTimeout(() => setSavedNotice(false), 2500);
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  return (
    <div class={styles.page}>
      <div class={styles.pageHeader}>
        <h2 class={styles.pageTitle}>Settings</h2>
        <p class={styles.pageSub}>
          Configure MongoDB database tools, default backup folder, and software
          updates.
        </p>
      </div>

      {error && <div class={styles.errorBox}>{error}</div>}

      <Card
        title="MongoDB Database Tools"
        subtitle="Bundled inside HyperVault by default, with optional custom binary path overrides."
        actions={
          <Button
            variant="secondary"
            size="sm"
            leftIcon={<RefreshCw size={13} />}
            onClick={() => void refreshTools()}
          >
            Re-check
          </Button>
        }
      >
        {toolsStatus && (
          <div class={styles.toolList}>
            {[toolsStatus.mongodump, toolsStatus.mongorestore].map((tool) => {
              const sourceLabel =
                tool.source === "bundled"
                  ? "Built-in"
                  : tool.source === "managed"
                  ? "Managed"
                  : tool.source === "custom"
                  ? "Custom"
                  : tool.source === "system"
                  ? "System"
                  : "Missing";
              return (
                <div key={tool.name} class={styles.toolRow}>
                  <span class={styles.toolName}>{tool.name}</span>
                  <div style={{ display: "flex", alignItems: "center", gap: "6px" }}>
                    <Badge tone={tool.found ? "accent" : "danger"}>
                      {sourceLabel}
                    </Badge>
                    <Badge tone={tool.found ? "success" : "danger"}>
                      {tool.found
                        ? tool.version || tool.path || "Found"
                        : "Not found"}
                    </Badge>
                  </div>
                </div>
              );
            })}
          </div>
        )}

        <div class={styles.formGrid}>
          <Input
            label={
              <>
                Custom <code>mongodump</code> Path (optional)
              </>
            }
            mono
            type="text"
            placeholder="Uses built-in sidecar by default"
            value={mongodumpPath}
            onInput={(e) =>
              setMongodumpPath((e.target as HTMLInputElement).value)
            }
          />

          <Input
            label={
              <>
                Custom <code>mongorestore</code> Path (optional)
              </>
            }
            mono
            type="text"
            placeholder="Uses built-in sidecar by default"
            value={mongorestorePath}
            onInput={(e) =>
              setMongorestorePath((e.target as HTMLInputElement).value)
            }
          />
        </div>
      </Card>

      <Card
        title="Default Backup Directory"
        subtitle="Local folder used for backups and scanned in Backup History."
      >
        <Input
          label="Folder Path"
          mono
          type="text"
          placeholder="Select default backup folder..."
          value={defaultOutputDir}
          onInput={(e) =>
            setDefaultOutputDir((e.target as HTMLInputElement).value)
          }
          rightElement={
            <Button
              variant="secondary"
              size="sm"
              leftIcon={<FolderOpen size={13} />}
              onClick={() => void handleBrowseDir()}
            >
              Browse
            </Button>
          }
        />

        <div class={styles.actionsRow}>
          <Button
            variant="primary"
            size="md"
            leftIcon={<Save size={14} />}
            disabled={saving}
            onClick={() => void handleSave()}
          >
            {saving ? "Saving..." : "Save Settings"}
          </Button>
          {savedNotice && (
            <span class={styles.savedToast}>Settings saved</span>
          )}
        </div>
      </Card>

      <Card
        title="Software Updates"
        subtitle="Check GitHub Releases for new versions of HyperVault."
      >
        <div class={styles.updateMeta}>
          <div class={styles.versionRow}>
            <span>Installed version:</span>
            <Badge tone="accent">v{updater.currentVersion}</Badge>
          </div>

          <div class={styles.actionsRow}>
            <Button
              variant="secondary"
              size="sm"
              leftIcon={<RefreshCw size={13} />}
              disabled={updater.checking || updater.installing}
              onClick={() => void updater.checkForUpdates(false)}
            >
              {updater.checking ? "Checking..." : "Check for Updates"}
            </Button>

            {updater.updateAvailable && updater.updateInfo && (
              <Button
                variant="accent"
                size="sm"
                disabled={updater.installing}
                onClick={() => void updater.installUpdate()}
                leftIcon={
                  updater.updateInfo.canAutoInstall ? (
                    <Download size={13} />
                  ) : (
                    <ExternalLink size={13} />
                  )
                }
              >
                {updater.installing
                  ? `Installing (${updater.downloadProgress}%)...`
                  : updater.updateInfo.canAutoInstall
                  ? `Install v${updater.updateInfo.version}`
                  : `Download v${updater.updateInfo.version}`}
              </Button>
            )}
          </div>
        </div>

        {updater.error && <div class={styles.errorBox}>{updater.error}</div>}

        {updater.installing && (
          <ProgressBar
            value={updater.downloadProgress}
            label="Downloading update..."
          />
        )}

        {updater.updateAvailable && updater.updateInfo ? (
          <>
            <div class={styles.updateHighlight}>
              <Sparkles
                size={14}
                style={{
                  verticalAlign: "middle",
                  marginRight: "6px",
                  color: "var(--accent)",
                }}
              />
              HyperVault v{updater.updateInfo.version} is available!
            </div>
            {updater.updateInfo.body && (
              <pre class={styles.releaseNotes}>{updater.updateInfo.body}</pre>
            )}
          </>
        ) : (
          <div class={styles.updateStatus}>
            {updater.checking
              ? "Checking GitHub Releases for updates..."
              : "You are running the latest version of HyperVault."}
          </div>
        )}
      </Card>
    </div>
  );
}
