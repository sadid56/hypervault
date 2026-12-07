import { Database, Plus, Settings, Sparkles } from "lucide-preact";
import type { Profile } from "@/types";
import { Button } from "@/components/ui";
import styles from "@/styles/Sidebar.module.css";

interface SidebarProps {
  profiles: Profile[];
  selectedId: string | null;
  updateAvailable?: boolean;
  onSelect: (id: string) => void;
  onAddProfile: () => void;
  onOpenSettings: () => void;
  onOpenUpdates: () => void;
}

export function Sidebar({
  profiles,
  selectedId,
  updateAvailable = false,
  onSelect,
  onAddProfile,
  onOpenSettings,
  onOpenUpdates,
}: SidebarProps) {
  return (
    <aside class={styles.sidebar}>
      <div class={styles.brand}>
        <div class={styles.brandIcon}>
          <Database size={16} />
        </div>
        <div>
          <div class={styles.brandName}>Bakvo</div>
          <div class={styles.brandSub}>Database Backup &amp; Restore</div>
        </div>
      </div>

      <div class={styles.sectionHeader}>
        <span>Profiles</span>
        <span>{profiles.length}</span>
      </div>

      <div class={styles.list}>
        {profiles.length === 0 ? (
          <div class={styles.empty}>
            No connection profiles yet. Add one below to get started.
          </div>
        ) : (
          profiles.map((p) => {
            const dotClass =
              p.env === "production"
                ? styles.dotProduction
                : p.env === "staging"
                ? styles.dotStaging
                : styles.dotLocal;
            const isActive = p.id === selectedId;
            return (
              <button
                key={p.id}
                type="button"
                class={`${styles.item} ${isActive ? styles.itemActive : ""}`}
                onClick={() => onSelect(p.id)}
              >
                <span class={`${styles.dot} ${dotClass}`} />
                <div class={styles.itemMeta}>
                  <div class={styles.itemName}>{p.name}</div>
                  <div class={styles.itemHost}>{p.maskedHost}</div>
                </div>
              </button>
            );
          })
        )}
      </div>

      <div class={styles.footer}>
        <Button
          variant="primary"
          size="md"
          fullWidth
          leftIcon={<Plus size={14} />}
          onClick={onAddProfile}
        >
          Add Profile
        </Button>
        <Button
          variant="secondary"
          size="sm"
          fullWidth
          leftIcon={<Settings size={14} />}
          onClick={onOpenSettings}
        >
          Settings
        </Button>
        <Button
          variant="ghost"
          size="sm"
          fullWidth
          leftIcon={<Sparkles size={14} />}
          onClick={onOpenUpdates}
        >
          {updateAvailable ? "Update Available!" : "Check for Updates"}
        </Button>
      </div>
    </aside>
  );
}
