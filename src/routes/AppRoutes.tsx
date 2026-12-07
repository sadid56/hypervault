import { Navigate, Route, Routes, useNavigate } from "react-router-dom";
import { BackupPanel } from "@/components/BackupPanel";
import { HistoryList } from "@/components/HistoryList";
import { RestorePanel } from "@/components/RestorePanel";
import { useAppStore } from "@/store/useAppStore";
import type { Profile } from "@/types";

interface AppRoutesProps {
  activeProfile: Profile;
  toolsReady: boolean;
}

export function AppRoutes({ activeProfile, toolsReady }: AppRoutesProps) {
  const navigate = useNavigate();
  const {
    outputDir,
    restoreFilePath,
    history,
    isRunning,
    setOutputDir,
    setRestoreFilePath,
    setIsRunning,
    refreshHistory,
  } = useAppStore();

  return (
    <Routes>
      <Route path="/" element={<Navigate to="/backup" replace />} />
      <Route
        path="/backup"
        element={
          <BackupPanel
            profile={activeProfile}
            outputDir={outputDir}
            onChangeOutputDir={setOutputDir}
            toolsReady={toolsReady}
            isRunning={isRunning}
            onRunningChange={setIsRunning}
            onBackupComplete={() => void refreshHistory(outputDir)}
          />
        }
      />
      <Route
        path="/restore"
        element={
          <RestorePanel
            profile={activeProfile}
            defaultDir={outputDir}
            filePath={restoreFilePath}
            onChangeFilePath={setRestoreFilePath}
            toolsReady={toolsReady}
            isRunning={isRunning}
            onRunningChange={setIsRunning}
          />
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
      <Route path="*" element={<Navigate to="/backup" replace />} />
    </Routes>
  );
}
