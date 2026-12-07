import { useState } from "preact/hooks";
import { Download, FolderOpen, Square } from "lucide-preact";
import { api } from "@/api";
import type { BackupResult, Profile } from "@/types";
import { Button, Card, Checkbox, Input } from "@/components/ui";
import styles from "@/styles/Panel.module.css";

interface BackupPanelProps {
  profile: Profile;
  outputDir: string;
  onChangeOutputDir: (dir: string) => void;
  toolsReady: boolean;
  isRunning: boolean;
  onRunningChange: (running: boolean) => void;
  onBackupComplete: () => void;
}

function slugify(name: string): string {
  return (
    name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "") || "backup"
  );
}

export function BackupPanel({
  profile,
  outputDir,
  onChangeOutputDir,
  toolsReady,
  isRunning,
  onRunningChange,
  onBackupComplete,
}: BackupPanelProps) {
  const [secondaryPreferred, setSecondaryPreferred] = useState(true);
  const [gzip, setGzip] = useState(true);
  const [encrypt, setEncrypt] = useState(false);
  const [passphrase, setPassphrase] = useState("");
  const [result, setResult] = useState<BackupResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const handleBrowse = async () => {
    const dir = await api.pickFolder(outputDir || null);
    if (dir) onChangeOutputDir(dir);
  };

  const handleStart = async () => {
    setError(null);
    setResult(null);

    if (!outputDir.trim()) {
      setError("Please select an output directory.");
      return;
    }
    if (encrypt && !passphrase) {
      setError("Please enter an encryption passphrase.");
      return;
    }

    onRunningChange(true);
    try {
      const res = await api.runBackup({
        profileId: profile.id,
        outputDir: outputDir.trim(),
        secondaryPreferred,
        gzip,
        encrypt,
        passphrase: encrypt ? passphrase : undefined,
      });
      setResult(res);
      onBackupComplete();
    } catch (err) {
      setError(String(err));
    } finally {
      onRunningChange(false);
    }
  };

  const handleCancel = async () => {
    await api.cancelActiveOperation();
  };

  const filenamePreview = `${slugify(profile.name)}-YYYY-MM-DD_HH-mm-ss.gz${
    encrypt ? ".enc" : ""
  }`;

  return (
    <div class={styles.panel}>
      <Card
        title="Full Database Backup"
        subtitle={`Source: ${profile.name} (${profile.maskedHost})`}
      >
        <Input
          label="Output Directory"
          mono
          type="text"
          placeholder="Choose destination folder..."
          value={outputDir}
          onInput={(e) =>
            onChangeOutputDir((e.target as HTMLInputElement).value)
          }
          disabled={isRunning}
          rightElement={
            <Button
              variant="secondary"
              size="sm"
              leftIcon={<FolderOpen size={14} />}
              onClick={() => void handleBrowse()}
              disabled={isRunning}
            >
              Browse
            </Button>
          }
        />

        <div class={styles.field}>
          <label class={styles.label}>Output Filename Format</label>
          <div class={styles.preview}>{filenamePreview}</div>
        </div>

        <div class={styles.options}>
          <Checkbox
            checked={secondaryPreferred}
            onChange={setSecondaryPreferred}
            disabled={isRunning}
            label={
              <>
                Use <code>secondaryPreferred</code> read preference
              </>
            }
            description="Reduces load on the primary MongoDB node during backup"
          />

          <Checkbox
            checked={gzip}
            onChange={setGzip}
            disabled={isRunning}
            label={
              <>
                Gzip compression (<code>--gzip</code>)
              </>
            }
            description="Compresses the archive stream to save disk space"
          />

          <Checkbox
            checked={encrypt}
            onChange={setEncrypt}
            disabled={isRunning}
            label={
              <>
                Encrypt backup (<code>.gz.enc</code>)
              </>
            }
            description="Encrypts archive with Argon2id + AES-256-GCM"
          />
        </div>

        {encrypt && (
          <Input
            label="Encryption Passphrase"
            type="password"
            placeholder="Enter strong passphrase..."
            value={passphrase}
            onInput={(e) => setPassphrase((e.target as HTMLInputElement).value)}
            disabled={isRunning}
          />
        )}

        <div class={styles.actions}>
          {!isRunning ? (
            <Button
              variant="primary"
              size="md"
              leftIcon={<Download size={15} />}
              disabled={!toolsReady || !outputDir.trim()}
              onClick={() => void handleStart()}
            >
              Start Backup
            </Button>
          ) : (
            <Button
              variant="danger"
              size="md"
              leftIcon={<Square size={14} />}
              onClick={() => void handleCancel()}
            >
              Cancel Backup
            </Button>
          )}
        </div>

        {result && (
          <div class={styles.statusOk}>
            Saved <strong>{result.fileName}</strong> (
            {(result.sizeBytes / 1024).toFixed(1)} KB) in{" "}
            {(result.durationMs / 1000).toFixed(2)}s
          </div>
        )}

        {error && <div class={styles.statusErr}>{error}</div>}
      </Card>
    </div>
  );
}
