import { useEffect } from "preact/hooks";
import { CheckCircle2, Edit3, PlugZap, XCircle } from "lucide-preact";
import { api } from "@/api";
import { LogConsole } from "@/components/LogConsole";
import { ProfileModal } from "@/components/ProfileModal";
import { SettingsModal } from "@/components/SettingsModal";
import { Sidebar } from "@/components/Sidebar";
import { ToolStatusBanner } from "@/components/ToolStatusBanner";
import { UpdateModal } from "@/components/global/UpdateModal";
import { Badge, Button, Tabs } from "@/components/ui";
import { useAutoUpdater } from "@/hooks/useAutoUpdater";
import { AppRoutes } from "@/routes/AppRoutes";
import { useAppStore } from "@/store/useAppStore";
import styles from "@/styles/App.module.css";

export default function App() {
  const {
    profiles,
    selectedId,
    toolsStatus,
    settings,
    history,
    logs,
    testingConn,
    connResult,
    profileModalOpen,
    editingProfile,
    settingsModalOpen,
    updateModalOpen,
    init,
    refreshTools,
    selectProfile,
    saveProfile,
    deleteProfile,
    saveSettings,
    testConnection,
    appendLog,
    clearLogs,
    openProfileModal,
    closeProfileModal,
    setSettingsModalOpen,
    setUpdateModalOpen,
  } = useAppStore();

  const updater = useAutoUpdater();
  const { checkForUpdates } = updater;

  const activeProfile =
    profiles.find((p) => p.id === selectedId) ?? profiles[0] ?? null;

  useEffect(() => {
    void init();
    void checkForUpdates(true);
  }, [init, checkForUpdates]);

  useEffect(() => {
    let unlistenBackup: (() => void) | undefined;
    let unlistenRestore: (() => void) | undefined;

    void api.onBackupLog(appendLog).then((u) => {
      unlistenBackup = u;
    });
    void api.onRestoreLog(appendLog).then((u) => {
      unlistenRestore = u;
    });

    return () => {
      unlistenBackup?.();
      unlistenRestore?.();
    };
  }, [appendLog]);

  const toolsReady = Boolean(
    toolsStatus?.mongodump.found && toolsStatus?.mongorestore.found
  );

  return (
    <div class={styles.layout}>
      <Sidebar
        profiles={profiles}
        selectedId={activeProfile?.id ?? null}
        updateAvailable={updater.updateAvailable}
        onSelect={selectProfile}
        onAddProfile={() => openProfileModal(null)}
        onOpenSettings={() => setSettingsModalOpen(true)}
        onOpenUpdates={() => {
          setUpdateModalOpen(true);
          void updater.checkForUpdates(false);
        }}
      />

      <main class={styles.main}>
        {toolsStatus && (
          <ToolStatusBanner
            status={toolsStatus}
            onRefresh={() => void refreshTools()}
            onOpenSettings={() => setSettingsModalOpen(true)}
          />
        )}

        {activeProfile ? (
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
                {connResult && (
                  <span
                    class={`${styles.connStatus} ${
                      connResult.ok ? styles.connOk : styles.connErr
                    }`}
                    title={connResult.message}
                  >
                    {connResult.ok ? (
                      <CheckCircle2 size={13} />
                    ) : (
                      <XCircle size={13} />
                    )}
                    {connResult.ok
                      ? `Connected (${connResult.durationMs}ms)`
                      : connResult.message}
                  </span>
                )}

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
              ]}
            />

            <div class={styles.content}>
              <AppRoutes
                activeProfile={activeProfile}
                toolsReady={toolsReady}
              />
            </div>
          </>
        ) : (
          <div class={styles.emptyState}>
            <h2 class={styles.emptyTitle}>Welcome to Bakvo</h2>
            <p>
              Add a MongoDB connection profile to perform encrypted or
              compressed backups and safe restores.
            </p>
            <Button
              variant="primary"
              size="md"
              onClick={() => openProfileModal(null)}
            >
              + Add Connection Profile
            </Button>
          </div>
        )}

        <LogConsole logs={logs} onClear={clearLogs} />
      </main>

      {profileModalOpen && (
        <ProfileModal
          profile={editingProfile}
          onClose={closeProfileModal}
          onSave={saveProfile}
          onDelete={deleteProfile}
        />
      )}

      {settingsModalOpen && (
        <SettingsModal
          settings={settings}
          toolsStatus={toolsStatus}
          onClose={() => setSettingsModalOpen(false)}
          onSave={saveSettings}
        />
      )}

      {updateModalOpen && (
        <UpdateModal
          currentVersion={updater.currentVersion}
          checking={updater.checking}
          updateAvailable={updater.updateAvailable}
          updateInfo={updater.updateInfo}
          installing={updater.installing}
          downloadProgress={updater.downloadProgress}
          error={updater.error}
          onCheck={() => void updater.checkForUpdates(false)}
          onInstall={() => void updater.installUpdate()}
          onClose={() => setUpdateModalOpen(false)}
        />
      )}
    </div>
  );
}
