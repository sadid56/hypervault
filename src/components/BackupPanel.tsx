import { useState } from "preact/hooks";
import { useNavigate } from "react-router-dom";
import { Cloud, Download, FolderOpen, HardDrive, Layers, Plus } from "lucide-preact";
import { api } from "@/api";
import { Button, Checkbox, Input, Select } from "@/components/ui";
import { useAppStore } from "@/store/useAppStore";
import styles from "@/styles/Panel.module.css";
import type { Profile, StorageDestination } from "@/types";

interface BackupPanelProps {
  profile: Profile;
  outputDir: string;
  onChangeOutputDir: (dir: string) => void;
  toolsReady: boolean;
  isRunning: boolean;
}

function slugify(name: string): string {
  return (
    name
      .toLowerCase()
      .replace(/[^a-z0-9]+/g, "-")
      .replace(/^-+|-+$/g, "") || "backup"
  );
}

const PARALLEL_OPTIONS = [
  { value: "1", label: "1 — Low load" },
  { value: "2", label: "2 — Balanced" },
  { value: "4", label: "4 — Recommended" },
  { value: "8", label: "8 — Fast" },
];

export function BackupPanel({
  profile,
  outputDir,
  onChangeOutputDir,
  toolsReady,
  isRunning,
}: BackupPanelProps) {
  const navigate = useNavigate();
  const { cloudTargets, startBackup, openCloudModal } = useAppStore();

  const [destination, setDestination] = useState<StorageDestination>("local");
  const [selectedCloudId, setSelectedCloudId] = useState<string>("");
  const [secondaryPreferred, setSecondaryPreferred] = useState(true);
  const [gzip, setGzip] = useState(true);
  const [oplog, setOplog] = useState(false);
  const [parallelCollections, setParallelCollections] = useState(4);
  const [encrypt, setEncrypt] = useState(false);
  const [passphrase, setPassphrase] = useState("");
  const [error, setError] = useState<string | null>(null);

  const needsLocal = destination === "local" || destination === "both";
  const needsCloud = destination === "cloud" || destination === "both";
  const effectiveCloudId = selectedCloudId || cloudTargets[0]?.id || "";

  const handleBrowse = async () => {
    const dir = await api.pickFolder(outputDir || null);
    if (dir) onChangeOutputDir(dir);
  };

  const handleStart = () => {
    setError(null);

    if (needsLocal && !outputDir.trim()) {
      setError("Please select a local output directory.");
      return;
    }
    if (needsCloud && !effectiveCloudId) {
      setError("Please add or select a Cloudflare R2 / AWS S3 target.");
      return;
    }
    if (encrypt && !passphrase) {
      setError("Please enter an encryption passphrase.");
      return;
    }

    const selectedCloud = cloudTargets.find((t) => t.id === effectiveCloudId);
    const destinationLabel =
      destination === "local"
        ? outputDir.trim()
        : destination === "cloud"
        ? `s3://${selectedCloud?.bucket ?? "cloud"}`
        : `${outputDir.trim()} + s3://${selectedCloud?.bucket ?? "cloud"}`;

    startBackup(
      {
        profileId: profile.id,
        destination,
        outputDir: needsLocal ? outputDir.trim() : undefined,
        cloudTargetId: needsCloud ? effectiveCloudId : undefined,
        secondaryPreferred,
        gzip,
        oplog,
        parallelCollections,
        encrypt,
        passphrase: encrypt ? passphrase : undefined,
      },
      {
        profileName: profile.name,
        maskedHost: profile.maskedHost,
        destinationLabel,
      }
    );

    navigate("/operation");
  };

  const filenamePreview = `${slugify(profile.name)}-{date}.gz${
    encrypt ? ".enc" : ""
  }`;

  const canStart =
    toolsReady &&
    !isRunning &&
    (!needsLocal || Boolean(outputDir.trim())) &&
    (!needsCloud || Boolean(effectiveCloudId));

  return (
    <div class={styles.panel}>
      <div class={styles.section}>
        <div class={styles.field}>
          <label class={styles.label}>Save To</label>
          <div class={styles.segmented}>
            <button
              type="button"
              class={`${styles.segBtn} ${
                destination === "local" ? styles.segActive : ""
              }`}
              disabled={isRunning}
              onClick={() => setDestination("local")}
            >
              <HardDrive size={13} />
              Local Folder
            </button>
            <button
              type="button"
              class={`${styles.segBtn} ${
                destination === "cloud" ? styles.segActive : ""
              }`}
              disabled={isRunning}
              onClick={() => setDestination("cloud")}
            >
              <Cloud size={13} />
              Cloud (R2 / S3)
            </button>
            <button
              type="button"
              class={`${styles.segBtn} ${
                destination === "both" ? styles.segActive : ""
              }`}
              disabled={isRunning}
              onClick={() => setDestination("both")}
            >
              <Layers size={13} />
              Both
            </button>
          </div>
        </div>

        {needsLocal && (
          <Input
            label="Destination Folder"
            mono
            type="text"
            placeholder="Choose a folder..."
            value={outputDir}
            onInput={(e) =>
              onChangeOutputDir((e.target as HTMLInputElement).value)
            }
            disabled={isRunning}
            rightElement={
              <Button
                variant="secondary"
                size="sm"
                class={styles.inlineBtn}
                leftIcon={<FolderOpen size={14} />}
                onClick={() => void handleBrowse()}
                disabled={isRunning}
              >
                Browse
              </Button>
            }
          />
        )}

        {needsCloud && (
          <div class={styles.cloudRow}>
            <Select
              label="Cloud Target"
              value={effectiveCloudId}
              disabled={isRunning || cloudTargets.length === 0}
              options={
                cloudTargets.length === 0
                  ? [{ value: "", label: "No cloud targets configured" }]
                  : cloudTargets.map((t) => ({
                      value: t.id,
                      label: t.name,
                      description: `s3://${t.bucket}${
                        t.prefix ? `/${t.prefix}` : ""
                      }`,
                    }))
              }
              onChange={(val) => setSelectedCloudId(val)}
            />
            <Button
              variant="secondary"
              size="sm"
              class={styles.inlineBtn}
              leftIcon={<Plus size={13} />}
              disabled={isRunning}
              onClick={() => openCloudModal(null)}
            >
              Add R2 / S3
            </Button>
          </div>
        )}

        <div class={styles.grid2}>
          <Select
            label="Concurrency"
            value={String(parallelCollections)}
            disabled={isRunning}
            options={PARALLEL_OPTIONS}
            onChange={(val) => setParallelCollections(Number(val) || 4)}
          />
          <div class={styles.field}>
            <label class={styles.label}>File Name</label>
            <div class={styles.preview}>{filenamePreview}</div>
          </div>
        </div>
      </div>

      <div class={styles.divider} />

      <div class={styles.section}>
        <div class={styles.optionsGrid}>
          <Checkbox
            checked={secondaryPreferred}
            onChange={setSecondaryPreferred}
            disabled={isRunning}
            label="Use secondary replica"
            description="Avoids load on primary"
          />

          <Checkbox
            checked={oplog}
            onChange={setOplog}
            disabled={isRunning}
            label="Include oplog snapshot"
            description="Safe during live writes"
          />

          <Checkbox
            checked={gzip}
            onChange={setGzip}
            disabled={isRunning}
            label="Compress (Gzip)"
            description="Smaller file size"
          />

          <Checkbox
            checked={encrypt}
            onChange={setEncrypt}
            disabled={isRunning}
            label="Password protect"
            description="Encrypt before saving"
          />
        </div>

        {encrypt && (
          <Input
            label="Password"
            type="password"
            placeholder="Enter a strong password..."
            value={passphrase}
            onInput={(e) => setPassphrase((e.target as HTMLInputElement).value)}
            disabled={isRunning}
          />
        )}
      </div>

      <div class={styles.actions}>
        <Button
          variant="primary"
          size="md"
          leftIcon={<Download size={15} />}
          disabled={!canStart}
          onClick={handleStart}
        >
          Start Backup
        </Button>
      </div>

      {error && <div class={styles.statusErr}>{error}</div>}
    </div>
  );
}
