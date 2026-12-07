import { useState } from "preact/hooks";
import { Cloud, Edit3, PlugZap, Plus } from "lucide-preact";
import { api } from "@/api";
import { Badge, Button, Card } from "@/components/ui";
import { useAppStore } from "@/store/useAppStore";
import { toast } from "@/store/useToastStore";
import styles from "@/styles/StoragePage.module.css";
import type { CloudProvider, TestConnectionResult } from "@/types";

function providerLabel(p: CloudProvider): string {
  if (p === "cloudflare-r2") return "Cloudflare R2";
  if (p === "aws-s3") return "AWS S3";
  return "Custom S3";
}

export function StoragePage() {
  const { cloudTargets, openCloudModal } = useAppStore();
  const [testingId, setTestingId] = useState<string | null>(null);
  const [results, setResults] = useState<Record<string, TestConnectionResult>>(
    {}
  );

  const handleTest = async (id: string) => {
    const target = cloudTargets.find((t) => t.id === id);
    setTestingId(id);
    try {
      const res = await api.testCloudTarget(id);
      setResults((prev) => ({ ...prev, [id]: res }));
      if (res.ok) {
        toast.success(
          "Cloud Target Connected",
          `${target?.name ?? "Bucket"} reachable (${res.durationMs}ms)`
        );
      } else {
        toast.error("Cloud Connection Failed", res.message);
      }
    } catch (err) {
      const msg = String(err);
      setResults((prev) => ({
        ...prev,
        [id]: { ok: false, message: msg, durationMs: 0 },
      }));
      toast.error("Cloud Connection Failed", msg);
    } finally {
      setTestingId(null);
    }
  };

  return (
    <div class={styles.container}>
      <div class={styles.toolbar}>
        <span class={styles.subtitle}>
          Configure Cloudflare R2 or AWS S3 destinations for off-site backups.
        </span>
        <Button
          variant="primary"
          size="sm"
          leftIcon={<Plus size={14} />}
          onClick={() => openCloudModal(null)}
        >
          Add Cloud Target
        </Button>
      </div>

      {cloudTargets.length === 0 ? (
        <Card>
          <div class={styles.empty}>
            <Cloud
              size={24}
              style={{ marginBottom: "8px", color: "var(--text-muted)" }}
            />
            <div>No Cloudflare R2 or AWS S3 storage targets configured yet.</div>
          </div>
        </Card>
      ) : (
        <div class={styles.list}>
          {cloudTargets.map((target) => {
            const testRes = results[target.id];
            return (
              <div key={target.id} class={styles.targetCard}>
                <div class={styles.info}>
                  <div class={styles.titleRow}>
                    <span class={styles.name}>{target.name}</span>
                    <Badge tone="accent">{providerLabel(target.provider)}</Badge>
                  </div>
                  <div class={styles.meta}>
                    s3://{target.bucket}
                    {target.prefix ? `/${target.prefix}` : ""} &middot; region:{" "}
                    {target.region} &middot; key: {target.maskedAccessKey}
                  </div>
                  {testRes && (
                    <div
                      class={testRes.ok ? styles.statusOk : styles.statusErr}
                    >
                      {testRes.ok
                        ? `${testRes.message} (${testRes.durationMs}ms)`
                        : testRes.message}
                    </div>
                  )}
                </div>

                <div class={styles.actions}>
                  <Button
                    variant="secondary"
                    size="sm"
                    leftIcon={<PlugZap size={13} />}
                    disabled={testingId === target.id}
                    onClick={() => void handleTest(target.id)}
                  >
                    {testingId === target.id ? "Testing..." : "Test"}
                  </Button>
                  <Button
                    variant="secondary"
                    size="sm"
                    leftIcon={<Edit3 size={13} />}
                    onClick={() => openCloudModal(target)}
                  >
                    Edit
                  </Button>
                </div>
              </div>
            );
          })}
        </div>
      )}
    </div>
  );
}
