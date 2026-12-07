import { useEffect, useRef, useState } from "preact/hooks";
import {
  AlertTriangle,
  Edit3,
  MoreVertical,
  Plus,
  Settings,
  Trash2,
} from "lucide-preact";
import appIcon from "@/assets/icon.svg";
import { Button, Modal } from "@/components/ui";
import styles from "@/styles/Sidebar.module.css";
import type { Profile } from "@/types";

interface SidebarProps {
  profiles: Profile[];
  selectedId: string | null;
  isSettingsActive: boolean;
  updateAvailable?: boolean;
  onSelect: (id: string) => void;
  onAddProfile: () => void;
  onEditProfile: (profile: Profile) => void;
  onDeleteProfile: (profile: Profile) => Promise<void> | void;
  onOpenSettings: () => void;
}

interface MenuState {
  profile: Profile;
  top: number;
  left: number;
}

export function Sidebar({
  profiles,
  selectedId,
  isSettingsActive,
  updateAvailable = false,
  onSelect,
  onAddProfile,
  onEditProfile,
  onDeleteProfile,
  onOpenSettings,
}: SidebarProps) {
  const [openMenu, setOpenMenu] = useState<MenuState | null>(null);
  const [confirmDeleteProfile, setConfirmDeleteProfile] =
    useState<Profile | null>(null);
  const [deleting, setDeleting] = useState(false);
  const popoverRef = useRef<HTMLDivElement | null>(null);

  useEffect(() => {
    if (!openMenu) return;

    const handleMouseDown = (e: MouseEvent) => {
      const target = e.target as Node | null;
      if (popoverRef.current?.contains(target)) return;
      if (
        target instanceof Element &&
        target.closest("[data-sidebar-menu-trigger='true']")
      ) {
        return;
      }
      setOpenMenu(null);
    };

    const handleKeyDown = (e: KeyboardEvent) => {
      if (e.key === "Escape") {
        setOpenMenu(null);
      }
    };

    document.addEventListener("mousedown", handleMouseDown);
    document.addEventListener("keydown", handleKeyDown);
    return () => {
      document.removeEventListener("mousedown", handleMouseDown);
      document.removeEventListener("keydown", handleKeyDown);
    };
  }, [openMenu]);

  const handleToggleMenu = (
    e: MouseEvent,
    profile: Profile
  ) => {
    e.stopPropagation();
    if (openMenu?.profile.id === profile.id) {
      setOpenMenu(null);
      return;
    }
    const trigger = e.currentTarget as HTMLElement;
    const rect = trigger.getBoundingClientRect();
    const menuWidth = 140;
    const menuHeight = 76;
    const left = Math.min(
      window.innerWidth - menuWidth - 8,
      Math.max(8, rect.right - menuWidth)
    );
    const top = Math.min(
      window.innerHeight - menuHeight - 8,
      rect.bottom + 4
    );
    setOpenMenu({ profile, top, left });
  };

  const handleConfirmDelete = async () => {
    if (!confirmDeleteProfile) return;
    setDeleting(true);
    try {
      await onDeleteProfile(confirmDeleteProfile);
      setConfirmDeleteProfile(null);
    } finally {
      setDeleting(false);
    }
  };

  return (
    <aside class={styles.sidebar}>
      <div class={styles.brand}>
        <img src={appIcon} alt="HyperVault" class={styles.brandIconImg} />
        <div>
          <div class={styles.brandName}>HyperVault</div>
          <div class={styles.brandSub}>Database Backup &amp; Restore</div>
        </div>
      </div>

      <div class={styles.sectionHeader}>
        <span>Saved Databases</span>
        <span>{profiles.length}</span>
      </div>

      <div class={styles.list} onScroll={() => openMenu && setOpenMenu(null)}>
        {profiles.length === 0 ? (
          <div class={styles.empty}>
            Save a database profile locally (encrypted with AES-256-GCM) to
            run backups anytime.
          </div>
        ) : (
          profiles.map((p) => {
            const dotClass =
              p.env === "production"
                ? styles.dotProduction
                : p.env === "staging"
                ? styles.dotStaging
                : styles.dotLocal;
            const isActive = !isSettingsActive && p.id === selectedId;
            const isMenuOpen = openMenu?.profile.id === p.id;
            return (
              <div
                key={p.id}
                class={`${styles.itemRow} ${isActive ? styles.itemRowActive : ""}`}
              >
                <button
                  type="button"
                  class={styles.itemMain}
                  onClick={() => onSelect(p.id)}
                >
                  <span class={`${styles.dot} ${dotClass}`} />
                  <span class={styles.itemName} title={p.name}>
                    {p.name}
                  </span>
                </button>
                <button
                  type="button"
                  data-sidebar-menu-trigger="true"
                  class={`${styles.menuBtn} ${isMenuOpen ? styles.menuBtnOpen : ""}`}
                  aria-label={`Options for ${p.name}`}
                  aria-expanded={isMenuOpen}
                  onClick={(e) => handleToggleMenu(e, p)}
                >
                  <MoreVertical size={14} />
                </button>
              </div>
            );
          })
        )}
      </div>

      {openMenu && (
        <div
          ref={popoverRef}
          class={styles.popover}
          role="menu"
          style={{ top: `${openMenu.top}px`, left: `${openMenu.left}px` }}
        >
          <button
            type="button"
            role="menuitem"
            class={styles.popoverItem}
            onClick={() => {
              const target = openMenu.profile;
              setOpenMenu(null);
              onEditProfile(target);
            }}
          >
            <Edit3 size={13} />
            <span>Edit</span>
          </button>
          <button
            type="button"
            role="menuitem"
            class={`${styles.popoverItem} ${styles.popoverItemDanger}`}
            onClick={() => {
              const target = openMenu.profile;
              setOpenMenu(null);
              setConfirmDeleteProfile(target);
            }}
          >
            <Trash2 size={13} />
            <span>Delete</span>
          </button>
        </div>
      )}

      {confirmDeleteProfile && (
        <Modal
          variant="danger"
          title="Delete Database Profile"
          icon={<AlertTriangle size={16} />}
          onClose={() => !deleting && setConfirmDeleteProfile(null)}
          footerRight={
            <>
              <Button
                variant="secondary"
                size="sm"
                disabled={deleting}
                onClick={() => setConfirmDeleteProfile(null)}
              >
                Cancel
              </Button>
              <Button
                variant="danger"
                size="sm"
                disabled={deleting}
                onClick={() => void handleConfirmDelete()}
              >
                {deleting ? "Deleting..." : "Delete"}
              </Button>
            </>
          }
        >
          <p class={styles.confirmText}>
            Delete database profile{" "}
            <strong>{confirmDeleteProfile.name}</strong>? Its encrypted
            connection URI will be removed from the local vault. Existing backup
            files on disk will not be deleted.
          </p>
        </Modal>
      )}

      <div class={styles.footer}>
        <button
          type="button"
          class={styles.footerAddBtn}
          onClick={onAddProfile}
        >
          <Plus size={14} class={styles.footerAddIcon} />
          <span>Add Database</span>
        </button>
        <button
          type="button"
          class={`${styles.footerNavBtn} ${
            isSettingsActive ? styles.footerNavBtnActive : ""
          }`}
          onClick={onOpenSettings}
        >
          <Settings size={14} />
          <span>Settings</span>
          {updateAvailable && (
            <span class={styles.updateDot} title="Update available" />
          )}
        </button>
      </div>
    </aside>
  );
}
