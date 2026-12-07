#!/bin/bash

REPO="sadid56/HyperVault"
DISPLAY_NAME="HyperVault"
APP_BUNDLE_TARGET="/Applications/HyperVault.app"
BUNDLE_ID="com.hypervault.app"

show_help() {
    echo "HyperVault macOS Installer Script"
    echo "Usage:"
    echo "  setup/mac.sh [option]"
    echo ""
    echo "Options:"
    echo "  (no option)  Install or update to the latest macOS release"
    echo "  --uninstall  Uninstall HyperVault from /Applications"
    echo "  --help, -h   Show this help message"
}

uninstall_mac() {
    echo "Uninstalling ${DISPLAY_NAME} from macOS..."
    if [ -d "$APP_BUNDLE_TARGET" ]; then
        rm -rf "$APP_BUNDLE_TARGET"
        echo "Removed $APP_BUNDLE_TARGET"
    fi
    echo "${DISPLAY_NAME} uninstalled successfully!"
}

install_mac() {
    if [ "$(uname)" != "Darwin" ]; then
        echo "Error: setup/mac.sh is intended for macOS."
        exit 1
    fi

    echo "Checking latest release of ${DISPLAY_NAME} on GitHub..."
    LATEST_RELEASE=$(curl -s "https://api.github.com/repos/${REPO}/releases/latest")
    VERSION=$(echo "$LATEST_RELEASE" | grep '"tag_name":' | sed -E 's/.*"tag_name":\s*"([^"]+)".*/\1/')

    DOWNLOAD_URL=""
    if echo "$LATEST_RELEASE" | grep -q '"browser_download_url"'; then
        DOWNLOAD_URL=$(echo "$LATEST_RELEASE" | grep -o '"browser_download_url": "[^"]*' | grep -i "\.dmg" | head -n 1 | cut -d'"' -f4)
    fi

    if [ -z "$DOWNLOAD_URL" ]; then
        RECENT_RELEASES=$(curl -s "https://api.github.com/repos/${REPO}/releases?per_page=10")
        CANDIDATE_URL=$(echo "$RECENT_RELEASES" | grep -o '"browser_download_url": "[^"]*' | grep -i "\.dmg" | head -n 1 | cut -d'"' -f4)
        if [ -n "$CANDIDATE_URL" ]; then
            DOWNLOAD_URL="$CANDIDATE_URL"
            VERSION=$(echo "$CANDIDATE_URL" | sed -E 's/.*\/download\/([^/]+)\/.*/\1/')
        fi
    fi

    if [ -z "$VERSION" ]; then
        VERSION=$(curl -sI "https://github.com/${REPO}/releases/latest" | grep -i '^location:' | tr -d '\r' | sed -E 's/.*\/tag\/([^[:space:]]+).*/\1/')
    fi

    if [ -z "$VERSION" ]; then
        echo "Error: Could not retrieve latest version from GitHub."
        exit 1
    fi

    echo "Release version selected: ${VERSION}"

    if [ -z "$DOWNLOAD_URL" ]; then
        RELATIVE_URL=$(curl -sL "https://github.com/${REPO}/releases/expanded_assets/${VERSION}" | grep -o "/${REPO}/releases/download/[^\"]*" | grep -i "\.dmg" | head -n 1)
        if [ -n "$RELATIVE_URL" ]; then
            DOWNLOAD_URL="https://github.com${RELATIVE_URL}"
        fi
    fi

    if [ -z "$DOWNLOAD_URL" ]; then
        echo "Error: Could not find macOS .dmg release asset for version ${VERSION}."
        exit 1
    fi

    ASSET_NAME=$(basename "$DOWNLOAD_URL")
    echo "Downloading ${ASSET_NAME}..."
    TEMP_DIR=$(mktemp -d)
    TEMP_FILE="$TEMP_DIR/archive.dmg"

    curl -L -o "$TEMP_FILE" "$DOWNLOAD_URL"
    if [ $? -ne 0 ] || [ ! -s "$TEMP_FILE" ]; then
        echo "Error: Failed to download DMG."
        rm -rf "$TEMP_DIR"
        exit 1
    fi

    echo "Mounting ${ASSET_NAME}..."
    MOUNT_INFO=$(hdiutil mount -nobrowse "$TEMP_FILE" | grep "/Volumes/")
    MOUNT_POINT=$(echo "$MOUNT_INFO" | grep -o '/Volumes/[^ ]*')

    if [ -z "$MOUNT_POINT" ]; then
        MOUNT_POINT="/Volumes/HyperVault"
        hdiutil mount -nobrowse "$TEMP_FILE" >/dev/null 2>&1
    fi

    if [ ! -d "$MOUNT_POINT" ]; then
        echo "Error: Failed to mount DMG."
        rm -rf "$TEMP_DIR"
        exit 1
    fi

    APP_BUNDLE=$(find "$MOUNT_POINT" -maxdepth 2 -name "*.app" | head -n 1)
    if [ -z "$APP_BUNDLE" ]; then
        echo "Error: Could not find HyperVault.app inside the mounted DMG."
        hdiutil detach "$MOUNT_POINT" >/dev/null 2>&1
        rm -rf "$TEMP_DIR"
        exit 1
    fi

    echo "Installing ${DISPLAY_NAME} to /Applications..."
    if [ -d "$APP_BUNDLE_TARGET" ]; then
        rm -rf "$APP_BUNDLE_TARGET"
    fi

    cp -R "$APP_BUNDLE" "/Applications/"

    if command -v xattr >/dev/null 2>&1; then
        echo "Removing quarantine attributes..."
        xattr -cr "$APP_BUNDLE_TARGET"
    fi

    if command -v codesign >/dev/null 2>&1; then
        if ! codesign -dv "$APP_BUNDLE_TARGET" 2>&1 | grep -q "Authority=Developer ID"; then
            echo "Signing app locally for macOS security..."
            codesign --force --deep --sign - "$APP_BUNDLE_TARGET" >/dev/null 2>&1 || true
            tccutil reset SystemPolicyAllFiles "$BUNDLE_ID" >/dev/null 2>&1 || true
        fi
    fi

    echo "Detaching DMG..."
    hdiutil detach "$MOUNT_POINT" >/dev/null 2>&1
    rm -rf "$TEMP_DIR"

    echo "${DISPLAY_NAME} ${VERSION} installed/updated successfully in /Applications!"
}

case "$1" in
    --uninstall)
        uninstall_mac
        ;;
    --help|-h)
        show_help
        ;;
    *)
        if [ -n "$1" ]; then
            echo "Unknown option: $1"
            show_help
            exit 1
        fi
        install_mac
        ;;
esac
