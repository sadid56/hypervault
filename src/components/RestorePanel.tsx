import { useState } from "preact/hooks";
import { FileArchive, RotateCcw, Square } from "lucide-preact";
import { api } from "@/api";
import type { Profile, RestoreResult } from "@/types";
import { SafetyLockModal } from "@/components/SafetyLockModal";
import { Button, Card, Checkbox, Input } from "@/components/ui";
import styles from "@/styles/Panel.module.css";

interface RestorePanelProps {
  profile: Profile;
  defaultDir: string;
  filePath: string;
  onChangeFilePath: (path: string) => void;
  toolsReady: boolean;
  isRunning: boolean;
  onRunningChange: (running: boolean) => void;
}

export function RestorePanel({
  profile,
  defaultDir,
  filePath,
  onChangeFilePath,
  toolsReady,
  isRunning,
  onRunningChange,
}: RestorePanelProps) {
  const [dropCollections, setDropCollections] = useState(true);
  const [gzip, setGzip] = useState(true);
  const [passphrase, setPassphrase] = useState("");
  const [showSafetyModal, setShowSafetyModal] = useState(false);
  const [result, setResult] = useState<RestoreResult | null>(null);
  const [error, setError] = useState<string | null>(null);

  const isEncrypted = filePath.trim().endsWith(".enc");
  const requiresSafetyLock = profile.env === "production" || dropCollections;

  const handleBrowse = async () => {
    const picked = await api.pickBackupFile(defaultDir || null);
    if (picked) onChangeFilePath(picked);
  };

  const executeRestore = async () => {
    setShowSafetyModal(false);
    setError(null);
    setResult(null);
    onRunningChange(true);

    try {
      const res = await api.runRestore({
        profileId: profile.id,
        filePath: filePath.trim(),
        dropCollections,
        gzip,
        passphrase: isEncrypted ? passphrase : undefined,
      });
      setResult(res);
    } catch (err) {
      setError(String(err));
    } finally {
      onRunningChange(false);
    }
  };

  const handleStartClick = () => {
    setError(null);
    setResult(null);

    if (!filePath.trim()) {
      setError("Please select a backup file to restore.");
      return;
    }
    if (isEncrypted && !passphrase) {
      setError("Passphrase is required to decrypt this backup.");
      return;
    }

    if (requiresSafetyLock) {
      setShowSafetyModal(true);
    } else {
      void executeRestore();
    }
  };

  const handleCancel = async () => {
    await api.cancelActiveOperation();
  };

  const fileName = filePath.split(/[/\\]/).pop() || filePath;

  return (
    <div class={styles.panel}>
      <Card
        title="Full Database Restore"
        subtitle={`Target: ${profile.name} (${profile.maskedHost})`}
      >
        <Input
          label="Backup Archive (.gz or .gz.enc)"
          mono
          type="text"
          placeholder="Select backup archive..."
          value={filePath}
          onInput={(e) =>
            onChangeFilePath((e.target as HTMLInputElement).value)
          }
          disabled={isRunning}
          rightElement={
            <Button
              variant="secondary"
              size="sm"
              leftIcon={<FileArchive size={14} />}
              onClick={() => void handleBrowse()}
              disabled={isRunning}
            >
              Browse
            </Button>
          }
        />

        <div class={styles.options}>
          <Checkbox
            checked={dropCollections}
            onChange={setDropCollections}
            disabled={isRunning}
            label={
              <>
                Drop existing collections before restoring (<code>--drop</code>)
              </>
            }
            description="Replaces target database state completely (triggers Safety Lock)"
          />

          <Checkbox
            checked={gzip}
            onChange={setGzip}
            disabled={isRunning}
            label={
              <>
                Archive is Gzip compressed (<code>--gzip</code>)
              </>
            }
          />
        </div>

        {isEncrypted && (
          <Input
            label="Decryption Passphrase"
            type="password"
            placeholder="Enter archive passphrase..."
            value={passphrase}
            onInput={(e) => setPassphrase((e.target as HTMLInputElement).value)}
            disabled={isRunning}
          />
        )}

        <div class={styles.actions}>
          {!isRunning ? (
            <Button
              variant={profile.env === "production" ? "danger" : "primary"}
              size="md"
              leftIcon={<RotateCcw size={15} />}
              disabled={!toolsReady || !filePath.trim()}
              onClick={handleStartClick}
            >
              Restore to {profile.name}
            </Button>
          ) : (
            <Button
              variant="danger"
              size="md"
              leftIcon={<Square size={14} />}
              onClick={() => void handleCancel()}
            >
              Cancel Restore
            </Button>
          )}
        </div>

        {result && (
          <div class={styles.statusOk}>
            Restore completed in {(result.durationMs / 1000).toFixed(2)}s
          </div>
        )}

        {error && <div class={styles.statusErr}>{error}</div>}
      </Card>

      {showSafetyModal && (
        <SafetyLockModal
          profile={profile}
          dropCollections={dropCollections}
          fileName={fileName}
          onCancel={() => setShowSafetyModal(false)}
          onConfirm={() => void executeRestore()}
        />
      )}
    </div>
  );
}
