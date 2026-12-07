import { useState } from "preact/hooks";
import { Cloud } from "lucide-preact";
import { Button, Input, Modal, Select } from "@/components/ui";
import type { CloudProvider, CloudTarget, CloudTargetInput } from "@/types";

interface CloudTargetModalProps {
  target: CloudTarget | null;
  onClose: () => void;
  onSave: (input: CloudTargetInput) => Promise<CloudTarget>;
  onDelete?: (id: string) => Promise<void>;
}

const PROVIDER_OPTIONS = [
  {
    value: "cloudflare-r2",
    label: "Cloudflare R2",
    description: "Zero egress S3-compatible object storage",
  },
  {
    value: "aws-s3",
    label: "AWS S3",
    description: "Amazon Simple Storage Service",
  },
  {
    value: "custom-s3",
    label: "Custom S3-Compatible",
    description: "MinIO, DigitalOcean Spaces, Backblaze B2",
  },
];

export function CloudTargetModal({
  target,
  onClose,
  onSave,
  onDelete,
}: CloudTargetModalProps) {
  const isEdit = target !== null;
  const [name, setName] = useState(target?.name ?? "");
  const [provider, setProvider] = useState<CloudProvider>(
    target?.provider ?? "cloudflare-r2"
  );
  const [bucket, setBucket] = useState(target?.bucket ?? "");
  const [region, setRegion] = useState(target?.region ?? "auto");
  const [endpoint, setEndpoint] = useState(target?.endpoint ?? "");
  const [prefix, setPrefix] = useState(target?.prefix ?? "");
  const [accessKeyId, setAccessKeyId] = useState("");
  const [secretAccessKey, setSecretAccessKey] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);

  const handleProviderChange = (next: CloudProvider) => {
    setProvider(next);
    if (!isEdit) {
      if (next === "cloudflare-r2") {
        setRegion("auto");
      } else if (next === "aws-s3") {
        setRegion("us-east-1");
        setEndpoint("");
      }
    }
  };

  const handleSubmit = async (e?: Event) => {
    e?.preventDefault();
    setError(null);
    if (!name.trim()) {
      setError("Target name is required.");
      return;
    }
    if (!bucket.trim()) {
      setError("Bucket name is required.");
      return;
    }
    if (
      (provider === "cloudflare-r2" || provider === "custom-s3") &&
      !endpoint.trim()
    ) {
      setError("Endpoint URL is required for Cloudflare R2 / Custom S3.");
      return;
    }
    if (!isEdit && (!accessKeyId.trim() || !secretAccessKey.trim())) {
      setError("Access Key ID and Secret Access Key are required.");
      return;
    }

    setSaving(true);
    try {
      await onSave({
        id: target?.id,
        name: name.trim(),
        provider,
        bucket: bucket.trim(),
        region: region.trim() || (provider === "cloudflare-r2" ? "auto" : "us-east-1"),
        endpoint: endpoint.trim() || null,
        prefix: prefix.trim() || null,
        accessKeyId: accessKeyId.trim() || undefined,
        secretAccessKey: secretAccessKey.trim() || undefined,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async () => {
    if (!target || !onDelete) return;
    if (!confirmDelete) {
      setConfirmDelete(true);
      return;
    }
    setSaving(true);
    try {
      await onDelete(target.id);
      onClose();
    } catch (err) {
      setError(String(err));
      setSaving(false);
    }
  };

  return (
    <Modal
      title={isEdit ? "Edit Cloud Storage Target" : "New Cloud Storage Target"}
      icon={<Cloud size={16} />}
      onClose={onClose}
      footerLeft={
        isEdit && onDelete ? (
          <Button
            variant="danger"
            size="sm"
            disabled={saving}
            onClick={() => void handleDelete()}
          >
            {confirmDelete ? "Confirm Delete" : "Delete"}
          </Button>
        ) : undefined
      }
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
            {saving
              ? "Saving..."
              : isEdit
              ? "Save Changes"
              : "Save Cloud Target"}
          </Button>
        </>
      }
    >
      <form
        onSubmit={(e) => void handleSubmit(e)}
        style={{ display: "flex", flexDirection: "column", gap: "12px" }}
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

        <Input
          label="Target Name"
          type="text"
          placeholder="e.g. Prod R2 Bucket"
          value={name}
          onInput={(e) => setName((e.target as HTMLInputElement).value)}
          autoFocus
        />

        <Select
          label="Provider"
          value={provider}
          options={PROVIDER_OPTIONS}
          onChange={(val) => handleProviderChange(val as CloudProvider)}
        />

        <div style={{ display: "grid", gridTemplateColumns: "1fr 1fr", gap: "10px" }}>
          <Input
            label="Bucket"
            mono
            type="text"
            placeholder="my-db-backups"
            value={bucket}
            onInput={(e) => setBucket((e.target as HTMLInputElement).value)}
          />
          <Input
            label="Region"
            mono
            type="text"
            placeholder={provider === "cloudflare-r2" ? "auto" : "us-east-1"}
            value={region}
            onInput={(e) => setRegion((e.target as HTMLInputElement).value)}
          />
        </div>

        <Input
          label={
            provider === "aws-s3"
              ? "Endpoint URL (optional for AWS S3)"
              : "S3 Endpoint URL"
          }
          mono
          type="text"
          placeholder={
            provider === "cloudflare-r2"
              ? "https://<account-id>.r2.cloudflarestorage.com"
              : "https://s3.us-east-1.amazonaws.com"
          }
          value={endpoint}
          onInput={(e) => setEndpoint((e.target as HTMLInputElement).value)}
        />

        <Input
          label="Folder Prefix (optional)"
          mono
          type="text"
          placeholder="backups/mongodb"
          value={prefix}
          onInput={(e) => setPrefix((e.target as HTMLInputElement).value)}
        />

        <Input
          label={
            isEdit
              ? "Access Key ID (leave blank to keep stored secret)"
              : "Access Key ID"
          }
          mono
          type="text"
          placeholder={isEdit ? target.maskedAccessKey : "AKIA... / R2 Key ID"}
          value={accessKeyId}
          onInput={(e) => setAccessKeyId((e.target as HTMLInputElement).value)}
        />

        <Input
          label={
            isEdit
              ? "Secret Access Key (leave blank to keep stored secret)"
              : "Secret Access Key"
          }
          mono
          type="password"
          placeholder={
            isEdit ? "Stored securely in encrypted vault" : "Enter secret key..."
          }
          value={secretAccessKey}
          onInput={(e) =>
            setSecretAccessKey((e.target as HTMLInputElement).value)
          }
          hint="Credentials are encrypted locally with AES-256-GCM in your HyperVault vault."
        />
      </form>
    </Modal>
  );
}
