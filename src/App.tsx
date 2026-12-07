import { useEffect } from "preact/hooks";
import { useLocation, useNavigate } from "react-router-dom";
import { ArrowLeft, Edit3, PlugZap } from "lucide-preact";
import appIcon from "@/assets/icon.svg";
import { api } from "@/api";
import { CloudTargetModal } from "@/components/CloudTargetModal";
import { ProfileModal } from "@/components/ProfileModal";
import { Sidebar } from "@/components/Sidebar";
import { ToolStatusBanner } from "@/components/ToolStatusBanner";
import { Badge, Button, Tabs, ToastContainer } from "@/components/ui";
import { useAutoUpdater } from "@/hooks/useAutoUpdater";
import { AppRoutes } from "@/routes/AppRoutes";
import { useAppStore } from "@/store/useAppStore";
import { toast } from "@/store/useToastStore";
import styles from "@/styles/App.module.css";

export default function App() {
  const location = useLocation();
  const navigate = useNavigate();

  const {
    profiles,
    selectedId,
    cloudTargets,
    toolsStatus,
    history,
    isRunning,
    testingConn,
    profileModalOpen,
    editingProfile,
    cloudModalOpen,
    editingCloudTarget,
    init,
    refreshTools,
    selectProfile,
    saveProfile,
    deleteProfile,
    saveCloudTarget,
    deleteCloudTarget,
    testConnection,
    setOperationProgress,
    openProfileModal,
    closeProfileModal,
    closeCloudModal,
  } = useAppStore();

  const updater = useAutoUpdater();
  const { checkForUpdates } = updater;

  const activeProfile =
    profiles.find((p) => p.id === selectedId) ?? profiles[0] ?? null;
  const isSettingsPage = location.pathname === "/settings";
  const isOperationPage = location.pathname === "/operation";

  useEffect(() => {
    void init();
    void checkForUpdates(true);
  }, [init, checkForUpdates]);

  useEffect(() => {
    let unlistenBackupProg: (() => void) | undefined;
    let unlistenRestoreProg: (() => void) | undefined;

    void api.onBackupProgress(setOperationProgress).then((u) => {
      unlistenBackupProg = u;
    });
    void api.onRestoreProgress(setOperationProgress).then((u) => {
      unlistenRestoreProg = u;
    });

    return () => {
      unlistenBackupProg?.();
      unlistenRestoreProg?.();
    };
  }, [setOperationProgress]);

  const toolsReady = Boolean(
    toolsStatus?.mongodump.found && toolsStatus?.mongorestore.found
  );

  return (
    <div class={styles.layout}>
      <Sidebar
        profiles={profiles}
        selectedId={activeProfile?.id ?? null}
        isSettingsActive={isSettingsPage}
        updateAvailable={updater.updateAvailable}
        onSelect={(id) => {
          selectProfile(id);
          if (isSettingsPage || (isOperationPage && !isRunning)) {
            navigate("/backup");
          }
        }}
        onAddProfile={() => openProfileModal(null)}
        onEditProfile={(profile) => openProfileModal(profile)}
        onDeleteProfile={async (profile) => {
          try {
            await deleteProfile(profile.id);
            toast.success("Database Deleted", `Removed ${profile.name}`);
          } catch (err) {
            toast.error("Delete Failed", String(err));
          }
        }}
        onOpenSettings={() => navigate("/settings")}
      />

      <main class={styles.main}>
        {toolsStatus && (
          <ToolStatusBanner
            status={toolsStatus}
            onRefresh={() => void refreshTools()}
            onOpenSettings={() => navigate("/settings")}
          />
        )}

        {isSettingsPage ? (
          <>
            <header class={styles.header}>
              <div class={styles.headerLeft}>
                <h1 class={styles.profileTitle}>Preferences &amp; Updates</h1>
              </div>
              <div class={styles.headerActions}>
                <Button
                  variant="secondary"
                  size="sm"
                  leftIcon={<ArrowLeft size={13} />}
                  onClick={() => navigate("/backup")}
                >
                  Back
                </Button>
              </div>
            </header>
            <div class={styles.content}>
              <AppRoutes
                activeProfile={activeProfile}
                toolsReady={toolsReady}
                updater={updater}
              />
            </div>
          </>
        ) : isOperationPage ? (
          <div class={styles.content}>
            <AppRoutes
              activeProfile={activeProfile}
              toolsReady={toolsReady}
              updater={updater}
            />
          </div>
        ) : activeProfile ? (
          <>
            <header class={styles.header}>
              <div class={styles.headerLeft}>
                <h1 class={styles.profileTitle}>{activeProfile.name}</h1>
                <Badge tone={activeProfile.env} uppercase>
                  {activeProfile.env}
                </Badge>
                <span class={styles.hostTag}>{activeProfile.maskedHost}</span>
              </div>

              <div class={styles.headerActions}>
                <Button
                  variant="secondary"
                  size="sm"
                  leftIcon={<PlugZap size={13} />}
                  disabled={testingConn || !toolsStatus?.mongodump.found}
                  onClick={() => void testConnection()}
                >
                  {testingConn ? "Testing..." : "Test Connection"}
                </Button>

                <Button
                  variant="secondary"
                  size="sm"
                  leftIcon={<Edit3 size={13} />}
                  onClick={() => openProfileModal(activeProfile)}
                >
                  Edit
                </Button>
              </div>
            </header>

            <Tabs
              items={[
                { to: "/backup", label: "Backup" },
                { to: "/restore", label: "Restore" },
                { to: "/history", label: `History (${history.length})` },
                { to: "/storage", label: `Cloud Storage (${cloudTargets.length})` },
              ]}
            />

            <div class={styles.content}>
              <AppRoutes
                activeProfile={activeProfile}
                toolsReady={toolsReady}
                updater={updater}
              />
            </div>
          </>
        ) : (
          <div class={styles.emptyState}>
            <img src={appIcon} alt="HyperVault" class={styles.emptyIconImg} />
            <h2 class={styles.emptyTitle}>Welcome to HyperVault</h2>
            <p class={styles.emptyDesc}>
              Save a MongoDB connection profile securely in your encrypted vault to
              run fast backups to a local folder, Cloudflare R2, or AWS S3.
            </p>
            <Button
              variant="primary"
              size="md"
              onClick={() => openProfileModal(null)}
            >
              + Add Database Profile
            </Button>
          </div>
        )}
      </main>

      {profileModalOpen && (
        <ProfileModal
          profile={editingProfile}
          onClose={closeProfileModal}
          onSave={saveProfile}
          onDelete={deleteProfile}
        />
      )}

      {cloudModalOpen && (
        <CloudTargetModal
          target={editingCloudTarget}
          onClose={closeCloudModal}
          onSave={saveCloudTarget}
          onDelete={deleteCloudTarget}
        />
      )}

      <ToastContainer />
    </div>
  );
}
