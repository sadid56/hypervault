import { useState } from "preact/hooks";
import { useNavigate } from "react-router-dom";
import { FileArchive, RotateCcw } from "lucide-preact";
import { api } from "@/api";
import { SafetyLockModal } from "@/components/SafetyLockModal";
import { Button, Checkbox, Input } from "@/components/ui";
import { useAppStore } from "@/store/useAppStore";
import styles from "@/styles/Panel.module.css";
import type { Profile } from "@/types";

interface RestorePanelProps {
  profile: Profile;
  defaultDir: string;
  filePath: string;
  onChangeFilePath: (path: string) => void;
  toolsReady: boolean;
  isRunning: boolean;
}

export function RestorePanel({
  profile,
  defaultDir,
  filePath,
  onChangeFilePath,
  toolsReady,
  isRunning,
}: RestorePanelProps) {
  const navigate = useNavigate();
  const { startRestore } = useAppStore();

  const [dropCollections, setDropCollections] = useState(true);
  const [gzip, setGzip] = useState(true);
  const [passphrase, setPassphrase] = useState("");
  const [showSafetyModal, setShowSafetyModal] = useState(false);
  const [error, setError] = useState<string | null>(null);

  const isEncrypted = filePath.trim().endsWith(".enc");
  const requiresSafetyLock = profile.env === "production" || dropCollections;
  const fileName = filePath.split(/[/\\]/).pop() || filePath;

  const handleBrowse = async () => {
    const picked = await api.pickBackupFile(defaultDir || null);
    if (picked) onChangeFilePath(picked);
  };

  const executeRestore = () => {
    setShowSafetyModal(false);
    setError(null);

    startRestore(
      {
        profileId: profile.id,
        filePath: filePath.trim(),
        dropCollections,
        gzip,
        passphrase: isEncrypted ? passphrase : undefined,
      },
      {
        profileName: profile.name,
        maskedHost: profile.maskedHost,
        destinationLabel: fileName,
      }
    );

    navigate("/operation");
  };

  const handleStartClick = () => {
    setError(null);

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
      executeRestore();
    }
  };

  return (
    <div class={styles.panel}>
      <div class={styles.section}>
        <Input
          label="Backup File"
          mono
          type="text"
          placeholder="Select backup file (.gz or .gz.enc)..."
          value={filePath}
          onInput={(e) =>
            onChangeFilePath((e.target as HTMLInputElement).value)
          }
          disabled={isRunning}
          rightElement={
            <Button
              variant="secondary"
              size="sm"
              class={styles.inlineBtn}
              leftIcon={<FileArchive size={14} />}
              onClick={() => void handleBrowse()}
              disabled={isRunning}
            >
              Browse
            </Button>
          }
        />

        <div class={styles.optionsGrid}>
          <Checkbox
            checked={dropCollections}
            onChange={setDropCollections}
            disabled={isRunning}
            label="Replace collections"
            description="Drops existing data first"
          />

          <Checkbox
            checked={gzip}
            onChange={setGzip}
            disabled={isRunning}
            label="Compressed (Gzip)"
            description="Archive uses Gzip"
          />
        </div>

        {isEncrypted && (
          <Input
            label="Decryption Password"
            type="password"
            placeholder="Enter backup password..."
            value={passphrase}
            onInput={(e) => setPassphrase((e.target as HTMLInputElement).value)}
            disabled={isRunning}
          />
        )}
      </div>

      <div class={styles.actions}>
        <Button
          variant={profile.env === "production" ? "danger" : "primary"}
          size="md"
          leftIcon={<RotateCcw size={15} />}
          disabled={!toolsReady || isRunning || !filePath.trim()}
          onClick={handleStartClick}
        >
          Restore to {profile.name}
        </Button>
      </div>

      {error && <div class={styles.statusErr}>{error}</div>}

      {showSafetyModal && (
        <SafetyLockModal
          profile={profile}
          dropCollections={dropCollections}
          fileName={fileName}
          onCancel={() => setShowSafetyModal(false)}
          onConfirm={executeRestore}
        />
      )}
    </div>
  );
}
