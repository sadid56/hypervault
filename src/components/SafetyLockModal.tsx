import { useState } from "preact/hooks";
import { ShieldAlert } from "lucide-preact";
import type { Profile } from "@/types";
import { Button, Input, Modal } from "@/components/ui";

interface SafetyLockModalProps {
  profile: Profile;
  dropCollections: boolean;
  fileName: string;
  onCancel: () => void;
  onConfirm: () => void;
}

export function SafetyLockModal({
  profile,
  dropCollections,
  fileName,
  onCancel,
  onConfirm,
}: SafetyLockModalProps) {
  const [typed, setTyped] = useState("");
  const isProd = profile.env === "production";
  const matches =
    typed.trim() === profile.name || typed.trim() === "RESTORE";

  return (
    <Modal
      title="Production Safety Lock"
      icon={<ShieldAlert size={18} />}
      variant="danger"
      onClose={onCancel}
      footerRight={
        <>
          <Button variant="secondary" size="sm" onClick={onCancel}>
            Cancel
          </Button>
          <Button
            variant="danger"
            size="sm"
            disabled={!matches}
            onClick={onConfirm}
          >
            Confirm Restore
          </Button>
        </>
      }
    >
      <div
        style={{
          padding: "10px 12px",
          borderRadius: "var(--radius-sm)",
          background: "var(--danger-soft)",
          border: "1px solid var(--danger)",
          fontSize: "12.5px",
          lineHeight: 1.5,
        }}
      >
        You are about to restore <strong>{fileName}</strong> into{" "}
        <strong>{profile.name}</strong> ({profile.maskedHost}).
        {isProd && (
          <>
            <br />
            Target environment is <strong>PRODUCTION</strong>.
          </>
        )}
        {dropCollections && (
          <>
            <br />
            <code>--drop</code> is enabled — existing collections will be{" "}
            <strong>dropped and replaced</strong>.
          </>
        )}
      </div>

      <Input
        label={
          <>
            Type <strong>{profile.name}</strong> or <strong>RESTORE</strong> to
            unlock:
          </>
        }
        mono
        type="text"
        placeholder={profile.name}
        value={typed}
        onInput={(e) => setTyped((e.target as HTMLInputElement).value)}
        autoFocus
      />
    </Modal>
  );
}
