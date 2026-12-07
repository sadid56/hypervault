import { Navigate, Route, Routes, useNavigate } from "react-router-dom";
import { BackupPanel } from "@/components/BackupPanel";
import { HistoryList } from "@/components/HistoryList";
import { RestorePanel } from "@/components/RestorePanel";
import { StoragePage } from "@/components/StoragePage";
import type { useAutoUpdater } from "@/hooks/useAutoUpdater";
import { OperationPage } from "@/pages/OperationPage";
import { SettingsPage } from "@/pages/SettingsPage";
import { useAppStore } from "@/store/useAppStore";
import type { Profile } from "@/types";

interface AppRoutesProps {
  activeProfile: Profile | null;
  toolsReady: boolean;
  updater: ReturnType<typeof useAutoUpdater>;
}

export function AppRoutes({
  activeProfile,
  toolsReady,
  updater,
}: AppRoutesProps) {
  const navigate = useNavigate();
  const {
    outputDir,
    restoreFilePath,
    history,
    isRunning,
    setOutputDir,
    setRestoreFilePath,
    refreshHistory,
  } = useAppStore();

  return (
    <Routes>
      <Route path="/" element={<Navigate to="/backup" replace />} />
      <Route
        path="/backup"
        element={
          activeProfile ? (
            <BackupPanel
              profile={activeProfile}
              outputDir={outputDir}
              onChangeOutputDir={setOutputDir}
              toolsReady={toolsReady}
              isRunning={isRunning}
            />
          ) : (
            <Navigate to="/" replace />
          )
        }
      />
      <Route
        path="/restore"
        element={
          activeProfile ? (
            <RestorePanel
              profile={activeProfile}
              defaultDir={outputDir}
              filePath={restoreFilePath}
              onChangeFilePath={setRestoreFilePath}
              toolsReady={toolsReady}
              isRunning={isRunning}
            />
          ) : (
            <Navigate to="/" replace />
          )
        }
      />
      <Route
        path="/history"
        element={
          <HistoryList
            outputDir={outputDir}
            items={history}
            onRefresh={() => void refreshHistory(outputDir)}
            onRestoreFile={(filePath) => {
              setRestoreFilePath(filePath);
              navigate("/restore");
            }}
          />
        }
      />
      <Route path="/storage" element={<StoragePage />} />
      <Route path="/operation" element={<OperationPage />} />
      <Route path="/settings" element={<SettingsPage updater={updater} />} />
      <Route path="*" element={<Navigate to="/backup" replace />} />
    </Routes>
  );
}
