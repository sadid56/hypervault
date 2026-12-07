import { useEffect, useState } from "preact/hooks";
import { useNavigate } from "react-router-dom";
import {
  ArrowLeft,
  CheckCircle2,
  Clock,
  FolderSearch,
  History,
  Loader2,
  Square,
  XCircle,
} from "lucide-preact";
import { api } from "@/api";
import { Badge, Button, Card, ProgressBar, type BadgeTone } from "@/components/ui";
import { useAppStore } from "@/store/useAppStore";
import styles from "@/styles/OperationPage.module.css";
import type { ProgressEvent } from "@/types";

function formatDuration(ms: number): string {
  const totalSec = Math.max(0, Math.round(ms / 1000));
  const mins = Math.floor(totalSec / 60);
  const secs = totalSec % 60;
  if (mins >= 60) {
    const hrs = Math.floor(mins / 60);
    return `${hrs}h ${mins % 60}m ${secs}s`;
  }
  if (mins > 0) return `${mins}m ${secs}s`;
  return `${secs}s`;
}

function formatBytes(bytes: number): string {
  if (bytes < 1024) return `${bytes} B`;
  if (bytes < 1024 * 1024) return `${(bytes / 1024).toFixed(1)} KB`;
  if (bytes < 1024 * 1024 * 1024) {
    return `${(bytes / (1024 * 1024)).toFixed(2)} MB`;
  }
  return `${(bytes / (1024 * 1024 * 1024)).toFixed(2)} GB`;
}

const PHASE_LABELS: Record<ProgressEvent["phase"], string> = {
  initializing: "Initializing",
  dumping: "Dumping Collections",
  encrypting: "Encrypting Archive",
  uploading: "Uploading to Cloud",
  decrypting: "Decrypting Archive",
  restoring: "Restoring Collections",
  done: "Completed",
  error: "Failed",
  cancelled: "Cancelled",
};

function phaseTone(phase: ProgressEvent["phase"]): BadgeTone {
  if (phase === "done") return "success";
  if (phase === "error") return "danger";
  if (phase === "cancelled") return "warning";
  return "accent";
}

export function OperationPage() {
  const navigate = useNavigate();
  const {
    activeOperation,
    operationProgress,
    operationProgressUpdatedAt,
    isRunning,
    cancelOperation,
    clearOperation,
  } = useAppStore();

  const [now, setNow] = useState(() => Date.now());

  useEffect(() => {
    if (!isRunning) return;
    setNow(Date.now());
    const id = window.setInterval(() => setNow(Date.now()), 1000);
    return () => window.clearInterval(id);
  }, [isRunning]);

  if (!activeOperation) {
    return (
      <div class={styles.page}>
        <Card title="No Active Operation">
          <div style={{ color: "var(--text-secondary)", fontSize: "12.5px" }}>
            Start a backup or restore to track live progress and collection
            metrics here.
          </div>
          <div>
            <Button
              variant="primary"
              size="sm"
              leftIcon={<ArrowLeft size={13} />}
              onClick={() => navigate("/backup")}
            >
              Back to Backup
            </Button>
          </div>
        </Card>
      </div>
    );
  }

  const phase: ProgressEvent["phase"] =
    operationProgress?.phase ??
    (activeOperation.error
      ? "error"
      : activeOperation.backupResult || activeOperation.restoreResult
      ? "done"
      : "initializing");

  const rawOverallPercent =
    phase === "done" ? 100 : operationProgress?.overallPercent ?? 0;
  const overallPercent =
    phase === "done" ? 100 : Math.min(99, Math.floor(rawOverallPercent));

  const isIndeterminate =
    isRunning &&
    (phase === "initializing" ||
      ((phase === "dumping" || phase === "restoring") &&
        (operationProgress?.totalCollections ?? 0) === 0));

  const barTone =
    phase === "done"
      ? "success"
      : phase === "error" || phase === "cancelled"
      ? "danger"
      : "accent";

  const collections = operationProgress?.collections ?? [];
  const totalCollections = operationProgress?.totalCollections ?? 0;
  const completedCollections = operationProgress?.completedCollections ?? 0;
  const docsProcessed = operationProgress?.docsProcessed ?? 0;
  const docsTotal = operationProgress?.docsTotal ?? 0;

  const deltaMs =
    isRunning && operationProgressUpdatedAt != null
      ? Math.max(0, now - operationProgressUpdatedAt)
      : 0;
  const baseElapsedMs = operationProgress?.elapsedMs ?? 0;
  const displayElapsedMs = baseElapsedMs + deltaMs;
  const baseEtaMs = operationProgress?.etaMs;
  const displayEtaMs =
    baseEtaMs != null ? Math.max(0, baseEtaMs - deltaMs) : null;

  const showActiveCollection =
    isRunning &&
    (phase === "dumping" || phase === "restoring") &&
    Boolean(operationProgress?.activeCollection);

  const displayedCollections = isRunning
    ? [...collections].sort((a, b) => {
        const rank = (s: string) => (s === "active" ? 0 : s === "done" ? 1 : 2);
        return rank(a.status) - rank(b.status);
      })
    : collections;

  const handleBack = () => {
    const target = activeOperation.type === "restore" ? "/restore" : "/backup";
    clearOperation();
    navigate(target);
  };

  return (
    <div class={styles.page}>
      <div class={styles.topBar}>
        <div class={styles.titleGroup}>
          <div class={styles.titleRow}>
            <h2 class={styles.title}>
              {activeOperation.type === "backup" ? "Backing up" : "Restoring"}{" "}
              {activeOperation.profileName}
            </h2>
            <Badge tone={phaseTone(phase)}>{PHASE_LABELS[phase]}</Badge>
          </div>
          <div class={styles.subtitle}>
            {activeOperation.maskedHost} &middot;{" "}
            {activeOperation.destinationLabel}
          </div>
        </div>

        <div class={styles.topActions}>
          {isRunning ? (
            <Button
              variant="danger"
              size="sm"
              leftIcon={<Square size={13} />}
              onClick={() => void cancelOperation()}
            >
              Cancel {activeOperation.type === "backup" ? "Backup" : "Restore"}
            </Button>
          ) : (
            <>
              {activeOperation.type === "backup" &&
                activeOperation.backupResult?.filePath && (
                  <Button
                    variant="secondary"
                    size="sm"
                    leftIcon={<History size={13} />}
                    onClick={() => {
                      clearOperation();
                      navigate("/history");
                    }}
                  >
                    History
                  </Button>
                )}
              <Button
                variant="primary"
                size="sm"
                leftIcon={<ArrowLeft size={13} />}
                onClick={handleBack}
              >
                Done
              </Button>
            </>
          )}
        </div>
      </div>

      <Card>
        <div class={styles.heroTop}>
          <div class={styles.activeStep}>
            {showActiveCollection ? (
              <>
                {activeOperation.type === "restore"
                  ? "Restoring"
                  : "Backing up"}{" "}
                <span class={styles.activeNs}>
                  {operationProgress!.activeCollection}
                </span>
              </>
            ) : (
              operationProgress?.detail ?? PHASE_LABELS[phase]
            )}
          </div>
          <div class={styles.bigPct}>
            {isIndeterminate ? "…" : `${overallPercent}%`}
          </div>
        </div>

        <ProgressBar
          value={overallPercent}
          indeterminate={isIndeterminate}
          tone={barTone}
        />

        {operationProgress?.bytesDone != null &&
          operationProgress?.bytesTotal != null && (
            <div class={styles.bytesBar}>
              Transferred: {formatBytes(operationProgress.bytesDone)} /{" "}
              {formatBytes(operationProgress.bytesTotal)}
            </div>
          )}

        <div class={styles.metricsGrid}>
          <div class={styles.metricBox}>
            <span class={styles.metricLabel}>Collections</span>
            <span class={styles.metricValue}>
              {completedCollections} / {totalCollections}
            </span>
          </div>
          <div class={styles.metricBox}>
            <span class={styles.metricLabel}>Documents</span>
            <span class={styles.metricValue}>
              {docsTotal > 0
                ? `${docsProcessed.toLocaleString()} / ${docsTotal.toLocaleString()}`
                : docsProcessed.toLocaleString()}
            </span>
          </div>
          <div class={styles.metricBox}>
            <span class={styles.metricLabel}>Elapsed</span>
            <span class={styles.metricValue}>
              {formatDuration(displayElapsedMs)}
            </span>
          </div>
          <div class={styles.metricBox}>
            <span class={styles.metricLabel}>Remaining</span>
            <span class={styles.metricValue}>
              {phase === "done"
                ? "0s"
                : phase === "error" || phase === "cancelled"
                ? "—"
                : displayEtaMs != null
                ? displayEtaMs < 1000
                  ? "< 1s"
                  : `~${formatDuration(displayEtaMs)}`
                : "Calculating..."}
            </span>
          </div>
        </div>
      </Card>

      <Card
        title={`Collections (${totalCollections})`}
        subtitle="Live progress per collection"
      >
        {collections.length === 0 ? (
          <div class={styles.discovering}>
            {isRunning && <Loader2 size={14} class={styles.colIconActive} />}
            <span>
              {isRunning
                ? "Connecting and discovering database collections..."
                : "No collection progress events were emitted."}
            </span>
          </div>
        ) : (
          <div class={styles.collectionsList}>
            {displayedCollections.map((col) => {
              const pct = col.status === "done" ? 100 : col.percent;
              return (
                <div key={col.name} class={styles.colRow}>
                  <div class={styles.colLeft}>
                    {col.status === "done" ? (
                      <CheckCircle2 size={14} class={styles.colIconDone} />
                    ) : col.status === "active" && isRunning ? (
                      <Loader2 size={14} class={styles.colIconActive} />
                    ) : col.status === "pending" ? (
                      <Clock size={14} class={styles.colIconPending} />
                    ) : (
                      <XCircle size={14} class={styles.colIconStopped} />
                    )}
                    <span class={styles.colName}>{col.name}</span>
                  </div>

                  <span class={styles.colDocs}>
                    {col.totalDocs > 0
                      ? `${col.currentDocs.toLocaleString()} / ${col.totalDocs.toLocaleString()} docs`
                      : col.currentDocs > 0
                      ? `${col.currentDocs.toLocaleString()} docs`
                      : col.status === "done"
                      ? "0 docs"
                      : col.status === "pending"
                      ? "Queued"
                      : "Preparing..."}
                  </span>

                  <div class={styles.miniTrack}>
                    <div
                      class={`${styles.miniFill} ${
                        col.status === "done" ? styles.miniFillDone : ""
                      }`}
                      style={{ width: `${Math.max(0, Math.min(100, pct))}%` }}
                    />
                  </div>

                  <span class={styles.colPct}>{pct.toFixed(0)}%</span>
                </div>
              );
            })}
          </div>
        )}
      </Card>

      {activeOperation.backupResult && (
        <div class={styles.summaryOk}>
          <div class={styles.summaryTitle}>
            <CheckCircle2 size={16} />
            Backup Completed Successfully
          </div>
          <div class={styles.summaryMeta}>
            Archive: <code>{activeOperation.backupResult.fileName}</code> (
            {formatBytes(activeOperation.backupResult.sizeBytes)}) &middot;{" "}
            {activeOperation.backupResult.collectionsDumped} collections &middot;{" "}
            {activeOperation.backupResult.totalDocuments.toLocaleString()} docs
            in {(activeOperation.backupResult.durationMs / 1000).toFixed(2)}s
            {activeOperation.backupResult.filePath && (
              <div>
                Local: <code>{activeOperation.backupResult.filePath}</code>
              </div>
            )}
            {activeOperation.backupResult.cloudLocation && (
              <div>
                Cloud: <code>{activeOperation.backupResult.cloudLocation}</code>
              </div>
            )}
          </div>
          {activeOperation.backupResult.filePath && (
            <div>
              <Button
                variant="secondary"
                size="sm"
                leftIcon={<FolderSearch size={13} />}
                onClick={() =>
                  void api.revealInFileManager(
                    activeOperation.backupResult!.filePath!
                  )
                }
              >
                Reveal in Finder / Explorer
              </Button>
            </div>
          )}
        </div>
      )}

      {activeOperation.restoreResult && (
        <div class={styles.summaryOk}>
          <div class={styles.summaryTitle}>
            <CheckCircle2 size={16} />
            Restore Completed Successfully
          </div>
          <div class={styles.summaryMeta}>
            Restored {activeOperation.restoreResult.collectionsRestored}{" "}
            collections (
            {activeOperation.restoreResult.totalDocuments.toLocaleString()}{" "}
            docs) in{" "}
            {(activeOperation.restoreResult.durationMs / 1000).toFixed(2)}s
          </div>
        </div>
      )}

      {activeOperation.error && (
        <div class={styles.summaryErr}>
          <div class={styles.summaryErrTitle}>
            <XCircle size={16} />
            {activeOperation.type === "backup" ? "Backup" : "Restore"} Failed
          </div>
          <div class={styles.summaryErrMsg}>{activeOperation.error}</div>
        </div>
      )}
    </div>
  );
}
