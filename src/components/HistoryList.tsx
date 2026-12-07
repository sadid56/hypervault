import { useState } from "preact/hooks";
import { FolderSearch, Lock, RefreshCw, RotateCcw, Trash2 } from "lucide-preact";
import { api } from "@/api";
import type { HistoryItem } from "@/types";
import { Badge, Button, Card } from "@/components/ui";
import styles from "@/styles/HistoryList.module.css";

interface HistoryListProps {
  outputDir: string;
  items: HistoryItem[];
  onRefresh: () => void;
  onRestoreFile: (filePath: string) => void;
}

function formatSize(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024)
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

function formatDate(iso: string): string {
  if (!iso) return "Unknown";
  const d = new Date(iso);
  return Number.isNaN(d.getTime()) ? iso : d.toLocaleString();
}

export function HistoryList({
  outputDir,
  items,
  onRefresh,
  onRestoreFile,
}: HistoryListProps) {
  const [confirmPath, setConfirmPath] = useState<string | null>(null);

  const handleReveal = async (filePath: string) => {
    await api.revealInFileManager(filePath);
  };

  const handleDelete = async (filePath: string) => {
    if (confirmPath !== filePath) {
      setConfirmPath(filePath);
      return;
    }
    await api.deleteBackupFile(filePath);
    setConfirmPath(null);
    onRefresh();
  };

  return (
    <div class={styles.container}>
      <div class={styles.toolbar}>
        <span class={styles.dirText}>
          {outputDir ? `Folder: ${outputDir}` : "No backup folder configured"}
        </span>
        <Button
          variant="secondary"
          size="sm"
          leftIcon={<RefreshCw size={13} />}
          onClick={onRefresh}
        >
          Refresh
        </Button>
      </div>

      {!outputDir ? (
        <Card>
          <div class={styles.empty}>
            Select an output directory in the Backup tab or Settings to view
            backup history.
          </div>
        </Card>
      ) : items.length === 0 ? (
        <Card>
          <div class={styles.empty}>
            No <code>.gz</code> or <code>.gz.enc</code> backups found in this
            folder.
          </div>
        </Card>
      ) : (
        <div class={styles.table}>
          {items.map((item) => (
            <div key={item.filePath} class={styles.row}>
              <div class={styles.info}>
                <div class={styles.nameRow}>
                  <span class={styles.fileName}>{item.fileName}</span>
                  {item.encrypted && (
                    <Badge tone="accent">
                      <Lock size={10} />
                      Encrypted
                    </Badge>
                  )}
                </div>
                <div class={styles.meta}>
                  {formatSize(item.sizeBytes)} &middot;{" "}
                  {formatDate(item.createdAt)}
                </div>
              </div>

              <div class={styles.actions}>
                <Button
                  variant="secondary"
                  size="sm"
                  leftIcon={<RotateCcw size={13} />}
                  onClick={() => onRestoreFile(item.filePath)}
                  title="Restore this backup"
                >
                  Restore
                </Button>
                <Button
                  variant="secondary"
                  size="sm"
                  leftIcon={<FolderSearch size={13} />}
                  onClick={() => void handleReveal(item.filePath)}
                  title="Reveal in Finder / Explorer"
                >
                  Reveal
                </Button>
                <Button
                  variant="dangerOutline"
                  size="sm"
                  leftIcon={<Trash2 size={13} />}
                  onClick={() => void handleDelete(item.filePath)}
                  title="Delete backup file"
                >
                  {confirmPath === item.filePath ? "Confirm?" : "Delete"}
                </Button>
              </div>
            </div>
          ))}
        </div>
      )}
    </div>
  );
}
