import { useCallback, useEffect, useRef, useState } from "preact/hooks";
import { check, type Update } from "@tauri-apps/plugin-updater";
import { relaunch } from "@tauri-apps/plugin-process";
import { openUrl } from "@tauri-apps/plugin-opener";
import { getVersion } from "@tauri-apps/api/app";
import tauriConfig from "../../src-tauri/tauri.conf.json";

const GITHUB_RELEASES_API =
  "https://api.github.com/repos/sadid56/HyperVault/releases?per_page=10";
const GITHUB_RELEASES_LATEST_URL =
  "https://github.com/sadid56/HyperVault/releases/latest";

export interface UpdateInfo {
  version: string;
  date?: string;
  body?: string;
  releaseUrl?: string;
  canAutoInstall: boolean;
}

const signedUpdatesEnabled = Boolean(
  (tauriConfig as { plugins?: { updater?: { pubkey?: string } } }).plugins
    ?.updater?.pubkey
);

const normalizeVersion = (v: string): string => v.trim().replace(/^v/i, "");

const isNewerVersion = (current: string, latest: string): boolean => {
  const cParts = normalizeVersion(current)
    .split(".")
    .map((n) => parseInt(n, 10) || 0);
  const lParts = normalizeVersion(latest)
    .split(".")
    .map((n) => parseInt(n, 10) || 0);
  for (let i = 0; i < Math.max(cParts.length, lParts.length); i++) {
    const c = cParts[i] || 0;
    const l = lParts[i] || 0;
    if (l > c) return true;
    if (c > l) return false;
  }
  return false;
};

export function useAutoUpdater() {
  const [currentVersion, setCurrentVersion] = useState("0.1.0");
  const [checking, setChecking] = useState(false);
  const [updateAvailable, setUpdateAvailable] = useState(false);
  const [updateInfo, setUpdateInfo] = useState<UpdateInfo | null>(null);
  const [installing, setInstalling] = useState(false);
  const [downloadProgress, setDownloadProgress] = useState(0);
  const [error, setError] = useState<string | null>(null);
  const pendingUpdateRef = useRef<Update | null>(null);

  useEffect(() => {
    void getVersion()
      .then((v) => setCurrentVersion(v))
      .catch(() => {});
  }, []);

  const checkForUpdates = useCallback(async (silent = false) => {
    setChecking(true);
    setError(null);
    try {
      const appVersion = await getVersion().catch(() => "0.1.0");
      setCurrentVersion(appVersion);

      if (signedUpdatesEnabled) {
        const update = await check();
        if (update) {
          pendingUpdateRef.current = update;
          setUpdateAvailable(true);
          setUpdateInfo({
            version: update.version,
            date: update.date,
            body: update.body,
            canAutoInstall: true,
          });
          return true;
        }
        setUpdateAvailable(false);
        setUpdateInfo(null);
        return false;
      }

      // Fallback: check GitHub Releases when signing key is not configured yet
      const res = await fetch(GITHUB_RELEASES_API, {
        headers: { Accept: "application/vnd.github+json" },
      });
      if (!res.ok) {
        if (!silent) setError(`Failed to check releases (HTTP ${res.status})`);
        return false;
      }
      const releases = (await res.json()) as Array<{
        tag_name: string;
        published_at?: string;
        body?: string;
        html_url?: string;
        draft?: boolean;
        prerelease?: boolean;
      }>;
      const latest = releases.find((r) => !r.draft && !r.prerelease);
      if (latest && isNewerVersion(appVersion, latest.tag_name)) {
        setUpdateAvailable(true);
        setUpdateInfo({
          version: normalizeVersion(latest.tag_name),
          date: latest.published_at,
          body: latest.body,
          releaseUrl: latest.html_url || GITHUB_RELEASES_LATEST_URL,
          canAutoInstall: false,
        });
        return true;
      }

      setUpdateAvailable(false);
      setUpdateInfo(null);
      return false;
    } catch (err) {
      if (!silent) setError(String(err));
      return false;
    } finally {
      setChecking(false);
    }
  }, []);

  const installUpdate = useCallback(async () => {
    const pending = pendingUpdateRef.current;
    if (!pending) {
      if (updateInfo?.releaseUrl) {
        await openUrl(updateInfo.releaseUrl);
      }
      return;
    }

    setInstalling(true);
    setDownloadProgress(0);
    setError(null);

    try {
      let downloaded = 0;
      let contentLength = 0;

      await pending.downloadAndInstall((event) => {
        if (event.event === "Started") {
          contentLength = event.data.contentLength ?? 0;
        } else if (event.event === "Progress") {
          downloaded += event.data.chunkLength;
          if (contentLength > 0) {
            setDownloadProgress(
              Math.min(100, Math.round((downloaded / contentLength) * 100))
            );
          }
        } else if (event.event === "Finished") {
          setDownloadProgress(100);
        }
      });

      await relaunch();
    } catch (err) {
      setError(String(err));
      setInstalling(false);
    }
  }, [updateInfo]);

  return {
    currentVersion,
    checking,
    updateAvailable,
    updateInfo,
    installing,
    downloadProgress,
    error,
    checkForUpdates,
    installUpdate,
  };
}
