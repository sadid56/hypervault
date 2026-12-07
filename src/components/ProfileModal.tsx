import { useState } from "preact/hooks";
import type { Environment, Profile, ProfileInput } from "@/types";
import { Button, Input, Modal, Select } from "@/components/ui";

interface ProfileModalProps {
  profile: Profile | null;
  onClose: () => void;
  onSave: (input: ProfileInput) => Promise<void>;
  onDelete?: (id: string) => Promise<void>;
}

const ENV_OPTIONS = [
  { value: "local", label: "Local (Green)" },
  { value: "staging", label: "Staging (Amber)" },
  { value: "production", label: "Production (Red)" },
];

export function ProfileModal({
  profile,
  onClose,
  onSave,
  onDelete,
}: ProfileModalProps) {
  const isEdit = profile !== null;
  const [name, setName] = useState(profile?.name ?? "");
  const [env, setEnv] = useState<Environment>(profile?.env ?? "local");
  const [uri, setUri] = useState("");
  const [saving, setSaving] = useState(false);
  const [error, setError] = useState<string | null>(null);
  const [confirmDelete, setConfirmDelete] = useState(false);

  const handleSubmit = async (e?: Event) => {
    e?.preventDefault();
    setError(null);
    if (!name.trim()) {
      setError("Profile name is required.");
      return;
    }
    if (!isEdit && !uri.trim()) {
      setError("MongoDB connection URI is required.");
      return;
    }

    setSaving(true);
    try {
      await onSave({
        id: profile?.id,
        name: name.trim(),
        env,
        provider: "mongodb",
        uri: uri.trim() ? uri.trim() : undefined,
      });
      onClose();
    } catch (err) {
      setError(String(err));
    } finally {
      setSaving(false);
    }
  };

  const handleDelete = async () => {
    if (!profile || !onDelete) return;
    if (!confirmDelete) {
      setConfirmDelete(true);
      return;
    }
    setSaving(true);
    try {
      await onDelete(profile.id);
      onClose();
    } catch (err) {
      setError(String(err));
      setSaving(false);
    }
  };

  return (
    <Modal
      title={isEdit ? "Edit Connection Profile" : "New Connection Profile"}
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
            {saving ? "Saving..." : isEdit ? "Save Changes" : "Create Profile"}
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

        <Input
          label="Profile Name"
          type="text"
          placeholder="e.g. Willro Prod"
          value={name}
          onInput={(e) => setName((e.target as HTMLInputElement).value)}
          autoFocus
        />

        <Select
          label="Environment"
          value={env}
          options={ENV_OPTIONS}
          onChange={(e) =>
            setEnv((e.target as HTMLSelectElement).value as Environment)
          }
        />

        <Input
          label={
            isEdit
              ? "MongoDB Connection URI (leave blank to keep stored Keychain URI)"
              : "MongoDB Connection URI"
          }
          type="password"
          mono
          placeholder={
            isEdit
              ? "Stored securely in OS Keychain"
              : "mongodb+srv://user:pass@cluster0.mongodb.net/mydb"
          }
          value={uri}
          onInput={(e) => setUri((e.target as HTMLInputElement).value)}
          hint={
            <>
              Stored exclusively in your OS Keychain under{" "}
              <code>com.bakvo.app</code>. Never written to plain text.
            </>
          }
        />
      </form>
    </Modal>
  );
}
