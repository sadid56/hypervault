#!/bin/bash

REPO="sadid56/HyperVault"
BIN_DIR="$HOME/.local/bin"
DESKTOP_DIR="$HOME/.local/share/applications"
ICON_DIR="$HOME/.local/share/icons"
APP_NAME="hypervault"
DISPLAY_NAME="HyperVault"
ICON_URL="https://raw.githubusercontent.com/${REPO}/main/src/assets/icon.svg"

show_help() {
    echo "HyperVault Linux Installer Script"
    echo "Usage:"
    echo "  setup/linux.sh [option]"
    echo ""
    echo "Options:"
    echo "  (no option)  Install or update to the latest Linux release"
    echo "  --uninstall  Uninstall HyperVault from your user directories"
    echo "  --help, -h   Show this help message"
}

uninstall_linux() {
    echo "Uninstalling ${DISPLAY_NAME} from Linux..."

    if [ -f "$BIN_DIR/$APP_NAME" ]; then
        rm "$BIN_DIR/$APP_NAME"
        echo "Removed binary from $BIN_DIR/$APP_NAME"
    fi

    if [ -f "$DESKTOP_DIR/$APP_NAME.desktop" ]; then
        rm "$DESKTOP_DIR/$APP_NAME.desktop"
        echo "Removed desktop entry from $DESKTOP_DIR/$APP_NAME.desktop"
    fi

    if [ -f "$ICON_DIR/$APP_NAME.svg" ]; then
        rm "$ICON_DIR/$APP_NAME.svg"
        echo "Removed icon from $ICON_DIR/$APP_NAME.svg"
    fi

    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1
    fi

    echo "${DISPLAY_NAME} uninstalled successfully!"
}

pick_linux_asset_from_json() {
    local JSON="$1"
    local HAS_AR_AND_TAR="$2"
    DOWNLOAD_URL=""
    IS_DEB=false

    if ! echo "$JSON" | grep -q '"browser_download_url"'; then
        return 1
    fi

    if [ "$HAS_AR_AND_TAR" = true ]; then
        DOWNLOAD_URL=$(echo "$JSON" | grep -o '"browser_download_url": "[^"]*' | grep -i "\.deb" | head -n 1 | cut -d'"' -f4)
        if [ -n "$DOWNLOAD_URL" ]; then
            IS_DEB=true
            return 0
        fi
    fi

    DOWNLOAD_URL=$(echo "$JSON" | grep -o '"browser_download_url": "[^"]*' | grep -i "\.AppImage" | head -n 1 | cut -d'"' -f4)
    if [ -n "$DOWNLOAD_URL" ]; then
        return 0
    fi

    return 1
}

install_linux() {
    mkdir -p "$BIN_DIR"
    mkdir -p "$DESKTOP_DIR"
    mkdir -p "$ICON_DIR"

    echo "Checking latest release of ${DISPLAY_NAME} on GitHub..."
    LATEST_RELEASE=$(curl -s "https://api.github.com/repos/${REPO}/releases/latest")
    VERSION=$(echo "$LATEST_RELEASE" | grep '"tag_name":' | sed -E 's/.*"tag_name":\s*"([^"]+)".*/\1/')

    HAS_AR_AND_TAR=false
    if command -v ar >/dev/null 2>&1 && command -v tar >/dev/null 2>&1; then
        HAS_AR_AND_TAR=true
    fi

    DOWNLOAD_URL=""
    IS_DEB=false

    if ! pick_linux_asset_from_json "$LATEST_RELEASE" "$HAS_AR_AND_TAR"; then
        RECENT_RELEASES=$(curl -s "https://api.github.com/repos/${REPO}/releases?per_page=10")
        if pick_linux_asset_from_json "$RECENT_RELEASES" "$HAS_AR_AND_TAR"; then
            VERSION=$(echo "$DOWNLOAD_URL" | sed -E 's/.*\/download\/([^/]+)\/.*/\1/')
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
        ASSET_PATHS=$(curl -sL "https://github.com/${REPO}/releases/expanded_assets/${VERSION}" | grep -o "/${REPO}/releases/download/[^\"]*")
        if [ "$HAS_AR_AND_TAR" = true ]; then
            RELATIVE_URL=$(echo "$ASSET_PATHS" | grep -i "\.deb" | head -n 1)
            if [ -n "$RELATIVE_URL" ]; then
                IS_DEB=true
                DOWNLOAD_URL="https://github.com${RELATIVE_URL}"
            fi
        fi
        if [ -z "$DOWNLOAD_URL" ]; then
            RELATIVE_URL=$(echo "$ASSET_PATHS" | grep -i "\.AppImage" | head -n 1)
            if [ -n "$RELATIVE_URL" ]; then
                DOWNLOAD_URL="https://github.com${RELATIVE_URL}"
            fi
        fi
    fi

    if [ -z "$DOWNLOAD_URL" ]; then
        echo "Error: Could not find a Linux release asset (.deb or .AppImage) for ${VERSION}."
        exit 1
    fi

    TEMP_DIR=$(mktemp -d)
    ASSET_FILE="$TEMP_DIR/$(basename "$DOWNLOAD_URL")"
    echo "Downloading $(basename "$DOWNLOAD_URL")..."
    curl -L -o "$ASSET_FILE" "$DOWNLOAD_URL"

    if [ $? -ne 0 ] || [ ! -s "$ASSET_FILE" ]; then
        echo "Error: Failed to download release asset."
        rm -rf "$TEMP_DIR"
        exit 1
    fi

    if [ "$IS_DEB" = true ]; then
        cd "$TEMP_DIR" || exit 1
        ar x "$ASSET_FILE"
        DATA_TAR=$(find . -maxdepth 1 -name "data.tar.*" | head -n 1)
        if [ -z "$DATA_TAR" ]; then
            echo "Error: Could not extract .deb archive."
            rm -rf "$TEMP_DIR"
            exit 1
        fi
        tar -xf "$DATA_TAR"
        BIN_FOUND=$(find ./usr/bin -maxdepth 1 -type f | head -n 1)
        if [ -n "$BIN_FOUND" ]; then
            cp "$BIN_FOUND" "$BIN_DIR/$APP_NAME"
            chmod +x "$BIN_DIR/$APP_NAME"
        fi
    else
        cp "$ASSET_FILE" "$BIN_DIR/$APP_NAME"
        chmod +x "$BIN_DIR/$APP_NAME"
    fi

    curl -fsSL -o "$ICON_DIR/$APP_NAME.svg" "$ICON_URL" >/dev/null 2>&1 || true

    cat <<EOF > "$DESKTOP_DIR/$APP_NAME.desktop"
[Desktop Entry]
Name=${DISPLAY_NAME}
Comment=Cross-Platform Database Backup & Restore
Exec=${BIN_DIR}/${APP_NAME}
Icon=${ICON_DIR}/${APP_NAME}.svg
Terminal=false
Type=Application
Categories=Utility;Database;
EOF

    if command -v update-desktop-database >/dev/null 2>&1; then
        update-desktop-database "$DESKTOP_DIR" >/dev/null 2>&1
    fi

    rm -rf "$TEMP_DIR"
    echo "${DISPLAY_NAME} ${VERSION} installed/updated successfully to ${BIN_DIR}/${APP_NAME}!"
}

case "$1" in
    --uninstall)
        uninstall_linux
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
        install_linux
        ;;
esac
